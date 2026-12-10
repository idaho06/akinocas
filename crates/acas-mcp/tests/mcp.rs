//! The MCP stdio handshake: the built `acas-mcp-serve` binary speaks newline-delimited JSON-RPC
//! 2.0 on stdin/stdout — `initialize`, `notifications/initialized`, `ping`, `tools/list` — and
//! stdout carries protocol only.
#![cfg(feature = "test-serve")]

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// The server process with its pipes.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: BufReader<ChildStdout>,
}

/// The `initialize` params the tests send.
fn init_params() -> Value {
    json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": {"name": "handshake-test", "version": "0.0.0"}
    })
}

impl Server {
    fn spawn() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_acas-mcp-serve"))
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
        }
    }

    fn send(&mut self, message: Value) {
        let mut line = serde_json::to_string(&message).expect("json");
        line.push('\n');
        let stdin = self.stdin.as_mut().expect("stdin open");
        stdin.write_all(line.as_bytes()).expect("write");
        stdin.flush().expect("flush");
    }

    /// Sends a request and reads its reply, asserting the reply line is one JSON value.
    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        self.reply()
    }

    /// Sends a notification (no reply expected).
    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    fn reply(&mut self) -> Value {
        let mut line = String::new();
        let read = self.lines.read_line(&mut line).expect("a reply line");
        assert!(read > 0, "the server closed stdout");
        serde_json::from_str(&line).expect("every stdout line is one JSON value")
    }

    /// Performs the handshake up to `notifications/initialized`.
    fn handshake(&mut self) {
        self.request(1, "initialize", init_params());
        self.notify("notifications/initialized", json!({}));
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn initialize_advertises_the_server_with_instructions() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    assert_eq!(init["jsonrpc"], "2.0");
    let result = &init["result"];
    assert_eq!(result["serverInfo"]["name"], "akinocas");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(result["capabilities"]["tools"].is_object(), "{init}");
    let instructions = result["instructions"]
        .as_str()
        .expect("instructions present");
    assert!(!instructions.is_empty());
    // After the initialized notification, ping answers with an empty result.
    s.notify("notifications/initialized", json!({}));
    let pong = s.request(2, "ping", json!({}));
    assert_eq!(pong["result"], json!({}));
}

#[test]
fn tools_list_has_the_engine_and_substitute_tools() {
    let mut s = Server::spawn();
    s.handshake();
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
            "define",
            "derivative",
            "entries",
            "entry",
            "expand",
            "factor",
            "integrate",
            "limit",
            "open",
            "plot",
            "reset",
            "save",
            "simplify",
            "solve",
            "substitute",
            "taylor"
        ],
        "{list}"
    );
}

#[test]
fn an_unknown_method_is_a_json_rpc_error() {
    let mut s = Server::spawn();
    s.handshake();
    let err = s.request(2, "bogus/method", json!({}));
    assert_eq!(err["error"]["code"], json!(-32601), "{err}");
}

#[test]
fn every_stdout_line_is_json_and_eof_exits_zero() {
    let mut s = Server::spawn();
    s.handshake();
    // Each reply() call already asserts its line parses as one JSON value.
    s.request(2, "ping", json!({}));
    s.request(3, "tools/list", json!({}));
    drop(s.stdin.take());
    let status = s.child.wait().expect("the server exits on EOF");
    assert_eq!(status.code(), Some(0), "{status:?}");
}
