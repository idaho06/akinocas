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

    /// Sends a request and reads its reply, asserting the reply line is one JSON value.
    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let mut line = String::new();
        let read = self.lines.read_line(&mut line).expect("a reply line");
        assert!(read > 0, "the server closed stdout");
        serde_json::from_str(&line).expect("every stdout line is one JSON value")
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
    assert_eq!(list["result"]["tools"], json!([]), "{list}");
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
    std::fs::write(&path, session.to_json()).unwrap();

    let mut s = Server::spawn(&[path.to_str().expect("utf-8 path")]);
    let info = s.handshake();
    assert_eq!(info["serverInfo"]["name"], "akinocas");
    let (code, err) = s.finish();
    assert_eq!(code, Some(0));
    assert!(err.contains("2 entries"), "{err}");
    assert!(err.contains("s.acas"), "{err}");
}
