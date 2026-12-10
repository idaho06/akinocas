//! The engine tools over pipes: `tools/call` against the scripted fake engine
//! (`ACAS_MCP_FAKE` / `ACAS_MCP_RECORD`), covering op mapping, result formatting, time-limit
//! plumbing, substitution without the engine, and error mapping.
#![cfg(feature = "test-serve")]

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// The server process with its pipes, its script and its request-record path.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: BufReader<ChildStdout>,
    record: PathBuf,
    _dir: tempfile::TempDir,
}

/// A scripted `Ok` response with these canonical results.
fn ok_script(results: &[&str]) -> Value {
    json!([{"Ok": {"results": results, "note": null}}])
}

impl Server {
    /// Spawns the serve binary with `script` (a JSON array of responses) as its fake engine.
    fn spawn(script: Value) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let script_path = dir.path().join("script.json");
        std::fs::write(&script_path, serde_json::to_string(&script).unwrap()).unwrap();
        let record = dir.path().join("record.json");
        let mut child = Command::new(env!("CARGO_BIN_EXE_acas-mcp-serve"))
            .env("ACAS_MCP_FAKE", &script_path)
            .env("ACAS_MCP_RECORD", &record)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("the server binary starts");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        Self {
            child,
            stdin: Some(stdin),
            lines: BufReader::new(stdout),
            record,
            _dir: dir,
        }
    }

    fn send(&mut self, message: Value) {
        let mut line = serde_json::to_string(&message).expect("json");
        line.push('\n');
        let stdin = self.stdin.as_mut().expect("stdin open");
        stdin.write_all(line.as_bytes()).expect("write");
        stdin.flush().expect("flush");
    }

    fn reply(&mut self) -> Value {
        let mut line = String::new();
        let read = self.lines.read_line(&mut line).expect("a reply line");
        assert!(read > 0, "the server closed stdout");
        serde_json::from_str(&line).expect("every stdout line is one JSON value")
    }

    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        self.reply()
    }

    fn handshake(&mut self) {
        self.request(
            1,
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "tools-test", "version": "0.0.0"}
            }),
        );
        self.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}}));
    }

    /// Calls the tool `name` with `arguments`.
    fn call(&mut self, id: i64, name: &str, arguments: Value) -> Value {
        self.request(
            id,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        )
    }

    /// The first text block of a tool result.
    fn text(res: &Value) -> &str {
        res["result"]["content"][0]["text"]
            .as_str()
            .expect("a text block")
    }

    /// Closes stdin, waits for the exit, and returns the exit code and the recorded requests.
    fn finish(mut self) -> (Option<i32>, Value) {
        drop(self.stdin.take());
        let status = self.child.wait().expect("the server exits on EOF");
        let record = std::fs::read_to_string(&self.record)
            .map(|text| serde_json::from_str(&text).expect("the record is JSON"))
            .unwrap_or_else(|_| json!([]));
        (status.code(), record)
    }
}

#[test]
fn simplify_returns_canonical_text_and_latex() {
    let mut s = Server::spawn(ok_script(&["5*x"]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "2x+3x"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("5*x"), "{res}");
    // A second content block carries the LaTeX form.
    let latex = res["result"]["content"][1]["text"]
        .as_str()
        .expect("a latex block");
    assert!(latex.contains('x'), "{res}");
    let (code, record) = s.finish();
    assert_eq!(code, Some(0));
    assert_eq!(record[0]["time_limit_ms"], json!(60_000), "{record}");
    assert!(record[0]["op"].get("Simplify").is_some(), "{record}");
}

#[test]
fn each_engine_tool_maps_to_its_operation() {
    let script = json!([
        {"Ok": {"results": ["y"], "note": null}},
        {"Ok": {"results": ["y"], "note": null}},
        {"Ok": {"results": ["y"], "note": null}},
        {"Ok": {"results": ["y"], "note": null}},
        {"Ok": {"results": ["y"], "note": null}},
        {"Ok": {"results": ["y"], "note": null}}
    ]);
    let mut s = Server::spawn(script);
    s.handshake();
    let cases = [
        ("simplify", json!({"expr": "x"}), "Simplify"),
        ("expand", json!({"expr": "x"}), "Expand"),
        ("factor", json!({"expr": "x"}), "Factor"),
        (
            "approximate",
            json!({"expr": "x", "digits": 5}),
            "Approximate",
        ),
        ("solve", json!({"expr": "x = 1"}), "Solve"),
        ("check", json!({"expr": "x = x"}), "Check"),
    ];
    for (i, (name, args, _)) in cases.iter().enumerate() {
        let res = s.call(2 + i as i64, name, args.clone());
        assert!(Server::text(&res).contains('y'), "{name}: {res}");
    }
    let (_, record) = s.finish();
    let ops: Vec<&str> = record
        .as_array()
        .expect("recorded requests")
        .iter()
        .map(|r| {
            r["op"]
                .as_object()
                .expect("an op object")
                .keys()
                .next()
                .expect("one variant")
                .as_str()
        })
        .collect();
    assert_eq!(
        ops,
        [
            "Simplify",
            "Expand",
            "Factor",
            "Approximate",
            "Solve",
            "Check"
        ],
        "{record}"
    );
}

#[test]
fn the_time_limit_is_overridable_per_call() {
    let mut s = Server::spawn(ok_script(&["1"]));
    s.handshake();
    s.call(2, "simplify", json!({"expr": "1", "time_limit_ms": 5000}));
    let (_, record) = s.finish();
    assert_eq!(record[0]["time_limit_ms"], json!(5000), "{record}");
}

#[test]
fn substitute_runs_in_the_tree_without_the_engine() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "substitute",
        json!({"expr": "x + 1", "pairs": [["x", "2"]]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("2 + 1"), "{res}");
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

#[test]
fn a_parse_error_is_a_tool_error() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "2+"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(!Server::text(&res).is_empty(), "{res}");
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

#[test]
fn an_engine_error_is_a_tool_error() {
    let mut s = Server::spawn(json!([{"Err": {"Math": "boom"}}]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "x"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("boom"), "{res}");
    s.finish();
}

#[test]
fn an_unknown_tool_is_a_json_rpc_error() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "bogus", json!({}));
    assert_eq!(res["error"]["code"], json!(-32602), "{res}");
    s.finish();
}
