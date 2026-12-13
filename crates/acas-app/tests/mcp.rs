//! `akinocas --mcp [--headless] [FILE.acas]`: the app binary itself serves the MCP server on
//! stdio, without opening a window.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use acas_expr::build::*;
use acas_session::{Provenance, Session};
use serde_json::{Value, json};

/// The app binary with its pipes.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: BufReader<ChildStdout>,
}

impl Server {
    /// Starts `akinocas --mcp --headless` plus extra `args`.
    fn spawn(args: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_acas-app"))
            .arg("--mcp")
            .arg("--headless")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary starts");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        Self {
            child,
            stdin: Some(stdin),
            lines: BufReader::new(stdout),
        }
    }

    fn send(&mut self, message: Value) {
        let mut line = serde_json::to_string(&message).expect("json");
        line.push('\n');
        let stdin = self.stdin.as_mut().expect("stdin open");
        stdin.write_all(line.as_bytes()).expect("write");
        stdin.flush().expect("flush");
    }

    /// Reads one reply line, asserting it is one JSON value.
    fn reply(&mut self) -> Value {
        let mut line = String::new();
        let read = self.lines.read_line(&mut line).expect("a reply line");
        assert!(read > 0, "the server closed stdout");
        serde_json::from_str(&line).expect("every stdout line is one JSON value")
    }

    /// Sends a notification (no reply expected).
    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Sends a request and reads its reply.
    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        self.reply()
    }

    /// Runs the handshake and returns the `initialize` result.
    fn handshake(&mut self) -> Value {
        let init = self.request(
            1,
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "app-mcp-test", "version": "0.0.0"}
            }),
        );
        self.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}}));
        init["result"].clone()
    }

    /// Closes stdin, waits for the exit, and returns the exit code and the captured stderr.
    fn finish(&mut self) -> (Option<i32>, String) {
        drop(self.stdin.take());
        let status = self.child.wait().expect("the server exits on EOF");
        let mut buf = Vec::new();
        if let Some(mut stderr) = self.child.stderr.take() {
            use std::io::Read;
            let _ = stderr.read_to_end(&mut buf);
        }
        (status.code(), String::from_utf8_lossy(&buf).into_owned())
    }
}

#[test]
fn the_app_binary_speaks_the_mcp_handshake() {
    let mut s = Server::spawn(&[]);
    let info = s.handshake();
    assert_eq!(info["serverInfo"]["name"], "akinocas");
    assert_eq!(info["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(info["capabilities"]["tools"].is_object(), "{info}");
    assert!(info["instructions"].as_str().is_some_and(|t| !t.is_empty()));
    let list = s.request(2, "tools/list", json!({}));
    let mut names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .expect("a tools array")
        .iter()
        .map(|t| t["name"].as_str().expect("a tool name"))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "append",
            "approximate",
            "check",
            "declare",
            "declare_function",
            "declare_matrix",
            "declare_vector",
            "define",
            "derivative",
            "entries",
            "entry",
            "expand",
            "factor",
            "integrate",
            "limit",
            "open",
            "parse",
            "plot",
            "redo",
            "reset",
            "save",
            "screenshot",
            "simplify",
            "solve",
            "steps",
            "substitute",
            "taylor",
            "undo"
        ],
        "{list}"
    );
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn a_missing_session_file_is_an_error() {
    let out = Command::new(env!("CARGO_BIN_EXE_acas-app"))
        .args(["--mcp", "--headless", "missing.acas"])
        .output()
        .expect("the binary runs");
    assert_eq!(out.status.code(), Some(1), "stdout: {:?}", out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("missing.acas"), "{err}");
}

#[test]
fn a_session_file_given_to_mcp_is_loaded() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    let mut session = Session::new();
    session.append(sym("x"), None, Provenance::Authored);
    session.append(int(2), None, Provenance::Authored);
    session.save_to(&path).unwrap();

    let mut s = Server::spawn(&[path.to_str().expect("utf-8 path")]);
    let info = s.handshake();
    assert_eq!(info["serverInfo"]["name"], "akinocas");
    let (code, err) = s.finish();
    assert_eq!(code, Some(0));
    assert!(err.contains("2 entries"), "{err}");
    assert!(err.contains("s.acas"), "{err}");
}

/// Calls the tool `name` with `arguments` through the real engine worker.
fn call(s: &mut Server, id: i64, name: &str, arguments: Value) -> Value {
    s.request(
        id,
        "tools/call",
        json!({"name": name, "arguments": arguments}),
    )
}

#[test]
fn tools_simplify_through_the_real_worker() {
    let mut s = Server::spawn(&[]);
    s.handshake();
    let res = call(&mut s, 2, "simplify", json!({"expr": "2x+3x"}));
    let text = res["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("5*x"), "{res}");
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn a_runaway_job_hits_the_per_call_time_limit() {
    // 9^9^9 has about 370 million digits; the 1.5 s per-call limit stops it.
    let mut s = Server::spawn(&[]);
    s.handshake();
    let res = call(
        &mut s,
        2,
        "simplify",
        json!({"expr": "9^9^9", "time_limit_ms": 1500}),
    );
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn innermost_first_returns_the_partial_result_of_a_runaway_power() {
    // The inner 9^9 reduces at once; the outer power hits the per-call limit, and the walk
    // replies with the tree so far and a note instead of an error.
    let mut s = Server::spawn(&[]);
    s.handshake();
    let res = call(
        &mut s,
        2,
        "simplify",
        json!({
            "expr": "9^9^9",
            "time_limit_ms": 1500,
            "evaluation_order": "innermost_first"
        }),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let text = res["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("9^387420489"), "{text}");
    assert!(text.contains("partial result"), "{text}");
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn a_cancelled_notification_suppresses_the_reply_and_the_server_stays_alive() {
    let mut s = Server::spawn(&[]);
    s.handshake();
    s.send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {"name": "simplify", "arguments": {"expr": "9^9^9"}}
    }));
    s.notify(
        "notifications/cancelled",
        json!({"requestId": 2, "reason": "test"}),
    );
    // A cancelled request receives no response, so the first reply after the cancel is the
    // ping's; the server must still answer it.
    let pong = s.request(3, "ping", json!({}));
    assert_eq!(pong["id"], json!(3), "{pong}");
    assert_eq!(pong["result"], json!({}), "{pong}");
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}
