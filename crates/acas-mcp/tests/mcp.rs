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
            "parse",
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
fn the_engine_and_plot_tools_advertise_the_format_argument() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    for name in [
        "simplify",
        "expand",
        "factor",
        "approximate",
        "solve",
        "check",
        "derivative",
        "integrate",
        "limit",
        "taylor",
        "plot",
    ] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == json!(name))
            .unwrap_or_else(|| panic!("{name} in {list}"));
        assert!(
            tool["inputSchema"]["properties"].get("format").is_some(),
            "{name} lacks the format argument: {tool}"
        );
    }
}

#[test]
fn initialize_advertises_resources_and_prompts_and_a_manual() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    let capabilities = &init["result"]["capabilities"];
    assert!(capabilities["tools"].is_object(), "{init}");
    assert!(capabilities["resources"].is_object(), "{init}");
    assert!(capabilities["prompts"].is_object(), "{init}");
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("instructions present");
    // The usage manual: the tools, the session rules, the default time limit, the resource,
    // and the step-by-step solving workflow with its worked example.
    for needle in [
        "simplify",
        "#1",
        "60 s",
        "acas://syntax",
        "step by step",
        "int(",
        "ellipse",
        "parse",
        "json",
    ] {
        assert!(
            instructions.contains(needle),
            "instructions lack {needle:?}: {instructions}"
        );
    }
}

#[test]
fn resources_list_has_the_syntax_resource() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "resources/list", json!({}));
    let resources = list["result"]["resources"]
        .as_array()
        .expect("a resources array");
    assert_eq!(resources.len(), 1, "{list}");
    assert_eq!(resources[0]["uri"], json!("acas://syntax"), "{list}");
    assert_eq!(resources[0]["mimeType"], json!("text/markdown"), "{list}");
    assert!(
        !resources[0]["name"].as_str().expect("a name").is_empty(),
        "{list}"
    );
}

#[test]
fn reading_the_syntax_resource_returns_the_reference() {
    let mut s = Server::spawn();
    s.handshake();
    let read = s.request(2, "resources/read", json!({"uri": "acas://syntax"}));
    let contents = read["result"]["contents"]
        .as_array()
        .expect("a contents array");
    assert_eq!(contents.len(), 1, "{read}");
    let text = contents[0]["text"].as_str().expect("a text content");
    assert!(text.contains("Input syntax"), "{text}");
    assert!(text.contains("x_1"), "{text}");
}

#[test]
fn reading_an_unknown_resource_is_a_json_rpc_error() {
    let mut s = Server::spawn();
    s.handshake();
    let res = s.request(2, "resources/read", json!({"uri": "acas://bogus"}));
    assert!(res["error"].is_object(), "{res}");
}

#[test]
fn prompts_list_has_start_session() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "prompts/list", json!({}));
    let prompts = list["result"]["prompts"]
        .as_array()
        .expect("a prompts array");
    assert_eq!(prompts.len(), 1, "{list}");
    assert_eq!(prompts[0]["name"], json!("start_session"), "{list}");
    assert!(
        !prompts[0]["description"]
            .as_str()
            .expect("a description")
            .is_empty(),
        "{list}"
    );
}

#[test]
fn getting_start_session_returns_its_messages() {
    let mut s = Server::spawn();
    s.handshake();
    let get = s.request(
        2,
        "prompts/get",
        json!({"name": "start_session", "arguments": {}}),
    );
    let messages = get["result"]["messages"]
        .as_array()
        .expect("a messages array");
    assert!(!messages.is_empty(), "{get}");
    assert_eq!(messages[0]["role"], json!("user"), "{get}");
    let text = messages[0]["content"]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("simplify"), "{text}");
    assert!(text.contains("step by step"), "{text}");
    assert!(text.contains("parse"), "{text}");
    assert!(text.contains("json"), "{text}");
}

#[test]
fn getting_an_unknown_prompt_is_a_json_rpc_error() {
    let mut s = Server::spawn();
    s.handshake();
    let res = s.request(2, "prompts/get", json!({"name": "bogus", "arguments": {}}));
    assert!(res["error"].is_object(), "{res}");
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
