//! The session precision and digits over MCP, against the scripted fake engine: `set_setting`
//! and `settings` for the two settings, and what the engine requests carry (the digits an
//! `approximate` call resolves to and the precision settings of every operation).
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
    /// Keeps the working directory alive for the server's lifetime.
    _dir: tempfile::TempDir,
}

impl Server {
    /// Spawns the serve binary with `script` (a JSON array of responses) as its fake engine.
    fn spawn(script: Value) -> Self {
        let dir = tempfile::tempdir().unwrap();
        Self::spawn_with(script, dir)
    }

    fn spawn_with(script: Value, dir: tempfile::TempDir) -> Self {
        let script_path = dir.path().join("script.json");
        std::fs::write(&script_path, serde_json::to_string(&script).unwrap()).unwrap();
        let record = dir.path().join("record.json");
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_acas-mcp-serve"));
        cmd.env("ACAS_MCP_FAKE", &script_path)
            .env("ACAS_MCP_RECORD", &record)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let mut child = cmd.spawn().expect("the server binary starts");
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

/// `n` scripted `Ok` responses with one result `y`.
fn script(n: usize) -> Value {
    Value::Array(
        (0..n)
            .map(|_| json!({"Ok": {"results": ["y"], "note": null}}))
            .collect(),
    )
}

fn set(s: &mut Server, id: i64, name: &str, value: &str) -> Value {
    s.call(id, "set_setting", json!({"name": name, "value": value}))
}

#[test]
fn set_setting_precision_and_digits_reply_the_changed_line() {
    let mut s = Server::spawn(script(0));
    s.handshake();
    assert_eq!(
        Server::text(&set(&mut s, 2, "precision", "mixed")),
        "precision = mixed"
    );
    assert_eq!(Server::text(&set(&mut s, 3, "digits", "12")), "digits = 12");
    let listed = s.call(4, "settings", json!({}));
    let text = Server::text(&listed);
    assert!(text.contains("precision = mixed\ndigits = 12\n"), "{text}");
    assert_eq!(
        Server::text(&set(&mut s, 5, "digits", "default")),
        "digits = default"
    );
    s.finish();
}

#[test]
fn set_setting_refuses_a_bad_precision_or_digits_as_a_tool_error() {
    let mut s = Server::spawn(script(0));
    s.handshake();
    let bad = set(&mut s, 2, "precision", "loose");
    assert_eq!(bad["result"]["isError"], json!(true), "{bad}");
    assert!(
        Server::text(&bad).contains("exact, mixed, approximate"),
        "{bad}"
    );
    for (i, value) in ["0", "101", "six"].iter().enumerate() {
        let bad = set(&mut s, 3 + i as i64, "digits", value);
        assert_eq!(bad["result"]["isError"], json!(true), "{value}: {bad}");
    }
    let listed = s.call(9, "settings", json!({}));
    let text = Server::text(&listed);
    assert!(
        text.contains("precision = exact\ndigits = default\n"),
        "{text}"
    );
    s.finish();
}

#[test]
fn set_setting_describes_the_new_names() {
    let mut s = Server::spawn(script(0));
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let description = |name: &str| {
        tools
            .iter()
            .find(|t| t["name"] == json!(name))
            .and_then(|t| t["description"].as_str())
            .unwrap_or_else(|| panic!("{name} in {list}"))
            .to_owned()
    };
    let set_setting = description("set_setting");
    assert!(
        set_setting.contains("precision") && set_setting.contains("digits"),
        "{set_setting}"
    );
    assert!(description("settings").contains("precision"));
    let approximate = description("approximate");
    assert!(approximate.contains("session"), "{approximate}");
    s.finish();
}

#[test]
fn approximate_resolves_its_digits_from_the_argument_then_the_session_then_ten() {
    let mut s = Server::spawn(script(3));
    s.handshake();
    s.call(2, "approximate", json!({"expr": "x"}));
    set(&mut s, 3, "digits", "12");
    s.call(4, "approximate", json!({"expr": "x"}));
    s.call(5, "approximate", json!({"expr": "x", "digits": 5}));
    let (_, record) = s.finish();
    let digits: Vec<&Value> = record
        .as_array()
        .expect("recorded requests")
        .iter()
        .map(|r| &r["op"]["Approximate"]["digits"])
        .collect();
    assert_eq!(digits, [&json!(10), &json!(12), &json!(5)], "{record}");
}

#[test]
fn every_operation_carries_the_session_precision() {
    let mut s = Server::spawn(script(2));
    s.handshake();
    s.call(2, "simplify", json!({"expr": "x"}));
    set(&mut s, 3, "precision", "mixed");
    set(&mut s, 4, "digits", "12");
    s.call(5, "simplify", json!({"expr": "x"}));
    let (_, record) = s.finish();
    let settings = |i: usize| &record[i]["settings"];
    assert_eq!(settings(0)["precision"], json!("Exact"), "{record}");
    assert_eq!(settings(0)["precision_digits"], json!(10), "{record}");
    assert_eq!(settings(1)["precision"], json!("Mixed"), "{record}");
    assert_eq!(settings(1)["precision_digits"], json!(12), "{record}");
}
