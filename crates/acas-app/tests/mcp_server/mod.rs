//! The headless MCP server the integration tests drive: `acas-app --mcp --headless` as a child
//! process with its stdin and stdout as the protocol channel, backed by the real engine.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// The app binary with its pipes.
pub struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: BufReader<ChildStdout>,
}

impl Server {
    /// Starts `akinocas --mcp --headless` plus extra `args`.
    pub fn spawn(args: &[&str]) -> Self {
        Self::spawn_in(Path::new("."), args)
    }

    /// [`Server::spawn`] with `dir` as the working directory, which bounds where `save` and
    /// `open` reach.
    pub fn spawn_in(dir: &Path, args: &[&str]) -> Self {
        Self::start(dir, &[&["--headless"], args].concat())
    }

    /// Starts `akinocas --mcp` with its window, which needs a display and stays open after stdin
    /// closes.
    pub fn spawn_windowed() -> Self {
        Self::start(Path::new("."), &[])
    }

    fn start(dir: &Path, args: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_acas-app"))
            .current_dir(dir)
            .arg("--mcp")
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

    pub fn send(&mut self, message: Value) {
        let mut line = serde_json::to_string(&message).expect("json");
        line.push('\n');
        let stdin = self.stdin.as_mut().expect("stdin open");
        stdin.write_all(line.as_bytes()).expect("write");
        stdin.flush().expect("flush");
    }

    /// Reads one reply line, asserting it is one JSON value.
    pub fn reply(&mut self) -> Value {
        let mut line = String::new();
        let read = self.lines.read_line(&mut line).expect("a reply line");
        assert!(read > 0, "the server closed stdout");
        serde_json::from_str(&line).expect("every stdout line is one JSON value")
    }

    /// Sends a notification (no reply expected).
    pub fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Sends a request and reads its reply.
    pub fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        self.reply()
    }

    /// Runs the handshake and returns the `initialize` result.
    pub fn handshake(&mut self) -> Value {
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
    pub fn finish(&mut self) -> (Option<i32>, String) {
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
