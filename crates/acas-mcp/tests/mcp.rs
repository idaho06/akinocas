//! The MCP stdio handshake: the built `acas-mcp-serve` binary speaks newline-delimited JSON-RPC
//! 2.0 on stdin/stdout — `initialize`, `notifications/initialized`, `ping`, `tools/list` — and
//! stdout carries protocol only.
#![cfg(feature = "test-serve")]

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// The server process with its pipes.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    /// Every stdout line, forwarded by a reader thread so reads can time out.
    lines: Receiver<String>,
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
        let (line_tx, lines): (Sender<String>, Receiver<String>) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        if line_tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            child,
            stdin: Some(stdin),
            lines,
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
        let line = self.lines.recv().expect("a reply line");
        serde_json::from_str(&line).expect("every stdout line is one JSON value")
    }

    /// Waits up to `secs` for a stdout line `pred` accepts, skipping the others; None on
    /// timeout — so a missing notification fails the test instead of hanging it.
    fn await_line(&mut self, secs: u64, pred: impl Fn(&Value) -> bool) -> Option<Value> {
        let deadline = Instant::now() + Duration::from_secs(secs);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let Ok(line) = self.lines.recv_timeout(remaining) else {
                return None;
            };
            let value: Value =
                serde_json::from_str(&line).expect("every stdout line is one JSON value");
            if pred(&value) {
                return Some(value);
            }
        }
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
            "library",
            "limit",
            "open",
            "parse",
            "plot",
            "prod",
            "redo",
            "reset",
            "save",
            "screenshot",
            "set_setting",
            "settings",
            "simplify",
            "solve",
            "solve_general",
            "steps",
            "substitute",
            "sum",
            "taylor",
            "undo"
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
        "solve_general",
        "check",
        "derivative",
        "integrate",
        "limit",
        "taylor",
        "sum",
        "prod",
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
fn sum_and_prod_advertise_required_expr_var_lower_upper() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    for name in ["sum", "prod"] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == json!(name))
            .unwrap_or_else(|| panic!("{name} in {list}"));
        let schema = &tool["inputSchema"];
        // Both bounds are required, unlike integrate's optional lower/upper.
        assert_eq!(
            schema["required"],
            json!(["expr", "var", "lower", "upper"]),
            "{tool}"
        );
        for field in ["expr", "lower", "upper"] {
            assert_eq!(
                schema["properties"][field]["type"],
                json!(["string", "number"]),
                "{name}.{field}: {tool}"
            );
        }
        assert_eq!(
            schema["properties"]["var"]["type"],
            json!("string"),
            "{name}.var: {tool}"
        );
        // Like integrate's and the other engine tools', the time limit and format stay optional.
        assert!(
            schema["properties"].get("time_limit_ms").is_some(),
            "{name} lacks time_limit_ms: {tool}"
        );
        assert!(
            schema["properties"].get("format").is_some(),
            "{name} lacks format: {tool}"
        );
    }
    let integrate = tools
        .iter()
        .find(|t| t["name"] == json!("integrate"))
        .expect("the integrate tool in {list}");
    assert_eq!(
        integrate["inputSchema"]["required"],
        json!(["expr", "var"]),
        "{integrate}"
    );
}

#[test]
fn simplify_and_expand_advertise_the_evaluation_order() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    for name in ["simplify", "expand"] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == json!(name))
            .unwrap_or_else(|| panic!("{name} in {list}"));
        let property = &tool["inputSchema"]["properties"]["evaluation_order"];
        assert!(
            property.is_object(),
            "{name} lacks evaluation_order: {tool}"
        );
        assert!(
            property.to_string().contains("innermost_first"),
            "{name}: {property}"
        );
    }
    let factor = tools
        .iter()
        .find(|t| t["name"] == json!("factor"))
        .expect("the factor tool");
    assert!(
        factor["inputSchema"]["properties"]
            .get("evaluation_order")
            .is_none(),
        "{factor}"
    );
}

#[test]
fn plot_advertises_the_exprs_argument_and_not_a_single_expr() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let tool = tools
        .iter()
        .find(|t| t["name"] == json!("plot"))
        .expect("the plot tool");
    let properties = &tool["inputSchema"]["properties"];
    let exprs = &properties["exprs"];
    assert!(
        exprs["type"] == json!("array") || exprs["type"] == json!(["array", "null"]),
        "{tool}"
    );
    assert_eq!(
        exprs["items"]["type"],
        json!(["string", "number"]),
        "{tool}"
    );
    assert!(
        properties.get("expr").is_none(),
        "the single-expr argument is gone: {tool}"
    );
}

#[test]
fn plot_advertises_transient_and_set_view() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let tool = tools
        .iter()
        .find(|t| t["name"] == json!("plot"))
        .expect("the plot tool");
    let properties = &tool["inputSchema"]["properties"];
    assert_eq!(properties["transient"]["type"], json!("boolean"), "{tool}");
    assert_eq!(properties["set_view"]["type"], json!("boolean"), "{tool}");
}

#[test]
fn plot_advertises_the_parameter_range_and_the_discrete_count() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let tool = tools
        .iter()
        .find(|t| t["name"] == json!("plot"))
        .expect("the plot tool");
    let properties = &tool["inputSchema"]["properties"];
    assert!(
        properties["t_min"]["type"].to_string().contains("string"),
        "{tool}"
    );
    assert!(
        properties["t_max"]["type"].to_string().contains("string"),
        "{tool}"
    );
    assert!(
        properties["points"]["type"].to_string().contains("integer"),
        "{tool}"
    );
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
        "acas://entries",
        "undo",
        "`steps`",
        "exprs",
        "transient",
        "set_view",
        "screenshot",
        "`zoo`",
        "`nan`",
        "`deg`",
        "`rad`",
        "`re`",
        "`conj`",
        "`phase`",
        "`compact`",
        "trailing `=`",
        "chained",
        "solve_general",
        "`library`",
    ] {
        assert!(
            instructions.contains(needle),
            "instructions lack {needle:?}: {instructions}"
        );
    }
}

#[test]
fn nothing_the_server_advertises_names_another_program() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    s.notify("notifications/initialized", json!({}));
    let advertised = [
        ("initialize", init),
        ("tools/list", s.request(2, "tools/list", json!({}))),
        ("resources/list", s.request(3, "resources/list", json!({}))),
        (
            "resources/read",
            s.request(4, "resources/read", json!({"uri": "acas://syntax"})),
        ),
        ("prompts/list", s.request(5, "prompts/list", json!({}))),
    ];
    // The other program's name, assembled so this file does not spell it out.
    let other_program = format!("De{}", "rive");
    for (method, reply) in advertised {
        assert!(
            !reply.to_string().contains(&other_program),
            "{method} mentions another program: {reply}"
        );
    }
}

#[test]
fn resources_list_has_the_syntax_and_entries_resources() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "resources/list", json!({}));
    let resources = list["result"]["resources"]
        .as_array()
        .expect("a resources array");
    let mut uris: Vec<&str> = resources
        .iter()
        .map(|r| r["uri"].as_str().expect("a uri"))
        .collect();
    uris.sort_unstable();
    assert_eq!(uris, ["acas://entries", "acas://syntax"], "{list}");
    let syntax = resources
        .iter()
        .find(|r| r["uri"] == json!("acas://syntax"))
        .expect("the syntax resource");
    assert_eq!(syntax["mimeType"], json!("text/markdown"), "{list}");
    let entries = resources
        .iter()
        .find(|r| r["uri"] == json!("acas://entries"))
        .expect("the entries resource");
    assert_eq!(entries["mimeType"], json!("application/json"), "{list}");
    assert!(
        !entries["name"].as_str().expect("a name").is_empty(),
        "{list}"
    );
}

#[test]
fn reading_the_entries_resource_returns_the_entries_as_json() {
    let mut s = Server::spawn();
    s.handshake();
    let appended = s.request(
        2,
        "tools/call",
        json!({"name": "append", "arguments": {"expr": "x^2"}}),
    );
    assert_ne!(appended["result"]["isError"], json!(true), "{appended}");
    let read = s.request(3, "resources/read", json!({"uri": "acas://entries"}));
    let contents = read["result"]["contents"]
        .as_array()
        .expect("a contents array");
    assert_eq!(contents.len(), 1, "{read}");
    let text = contents[0]["text"].as_str().expect("a text content");
    let lines: Vec<&str> = serde_json::from_str(text).expect("the body is a JSON array");
    assert_eq!(lines.len(), 1, "{text}");
    assert!(lines[0].contains("#1"), "{text}");
    assert!(lines[0].contains("x^2"), "{text}");
}

#[test]
fn subscribing_to_entries_then_appending_sends_a_resources_updated_notification() {
    let mut s = Server::spawn();
    s.handshake();
    let sub = s.request(2, "resources/subscribe", json!({"uri": "acas://entries"}));
    assert!(sub["result"].is_object(), "{sub}");
    let unsub = s.request(3, "resources/unsubscribe", json!({"uri": "acas://entries"}));
    assert!(unsub["result"].is_object(), "{unsub}");
    let sub = s.request(4, "resources/subscribe", json!({"uri": "acas://entries"}));
    assert!(sub["result"].is_object(), "{sub}");
    s.send(json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": {"name": "append", "arguments": {"expr": "x^2"}}
    }));
    // The append's reply and the update notification both arrive as lines.
    let reply = s
        .await_line(5, |line| line["id"] == json!(5))
        .expect("the append reply arrived");
    assert!(reply["result"].is_object(), "{reply}");
    let notification = s
        .await_line(5, |line| {
            line["method"] == json!("notifications/resources/updated")
        })
        .expect("the resources/updated notification arrived");
    assert_eq!(
        notification["params"]["uri"],
        json!("acas://entries"),
        "{notification}"
    );
}

#[test]
fn subscribing_to_an_unknown_resource_is_a_json_rpc_error() {
    let mut s = Server::spawn();
    s.handshake();
    let res = s.request(2, "resources/subscribe", json!({"uri": "acas://bogus"}));
    assert!(res["error"].is_object(), "{res}");
}

#[test]
fn undo_and_redo_tools_over_pipes() {
    let mut s = Server::spawn();
    s.handshake();
    let appended = s.request(
        2,
        "tools/call",
        json!({"name": "append", "arguments": {"expr": "x^2"}}),
    );
    assert!(
        appended["result"]["content"][0]["text"]
            .as_str()
            .expect("a text block")
            .contains("#1"),
        "{appended}"
    );
    let undo = s.request(3, "tools/call", json!({"name": "undo", "arguments": {}}));
    assert_ne!(undo["result"]["isError"], json!(true), "{undo}");
    let text = undo["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(!text.contains("#1"), "the entry is gone: {text}");
    let undo_again = s.request(4, "tools/call", json!({"name": "undo", "arguments": {}}));
    assert_ne!(undo_again["result"]["isError"], json!(true), "{undo_again}");
    assert_eq!(
        undo_again["result"]["content"][0]["text"],
        json!("nothing to undo"),
        "{undo_again}"
    );
    let redo = s.request(5, "tools/call", json!({"name": "redo", "arguments": {}}));
    assert_ne!(redo["result"]["isError"], json!(true), "{redo}");
    let text = redo["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("#1"), "{text}");
    assert!(text.contains("x^2"), "{text}");
}

#[test]
fn steps_tool_over_pipes_shows_the_entry_and_its_origin() {
    let mut s = Server::spawn();
    s.handshake();
    let appended = s.request(
        2,
        "tools/call",
        json!({"name": "append", "arguments": {"expr": "x^2"}}),
    );
    assert_ne!(appended["result"]["isError"], json!(true), "{appended}");
    let steps = s.request(
        3,
        "tools/call",
        json!({"name": "steps", "arguments": {"n": 1}}),
    );
    assert_ne!(steps["result"]["isError"], json!(true), "{steps}");
    let text = steps["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("#1: x^2"), "{text}");
    assert!(text.contains("from: typed"), "{text}");
    let unknown = s.request(
        4,
        "tools/call",
        json!({"name": "steps", "arguments": {"n": 9}}),
    );
    assert_eq!(unknown["result"]["isError"], json!(true), "{unknown}");
    let err = unknown["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(err.contains("no entry #9"), "{err}");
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
fn reading_the_syntax_resource_describes_arbitrary_constants() {
    let mut s = Server::spawn();
    s.handshake();
    let read = s.request(2, "resources/read", json!({"uri": "acas://syntax"}));
    let text = read["result"]["contents"][0]["text"]
        .as_str()
        .expect("a text content");
    assert!(text.contains("@1"), "{text}");
    assert!(text.contains("arbitrary constant"), "{text}");
}

#[test]
fn solve_advertises_systems_the_unknowns_and_arbitrary_constants() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let tool = tools
        .iter()
        .find(|t| t["name"] == json!("solve"))
        .expect("the solve tool");
    let description = tool["description"].as_str().expect("a description");
    assert!(description.contains("@1"), "{description}");
    assert!(description.contains("dependent"), "{description}");
    assert!(description.contains("inequalit"), "{description}");
    let vars = tool["inputSchema"]["properties"]["vars"]["description"]
        .as_str()
        .expect("the vars description");
    assert!(vars.contains("more variables than equations"), "{vars}");
}

#[test]
fn solve_general_advertises_the_integer_parameter_and_the_limits() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let tool = tools
        .iter()
        .find(|t| t["name"] == json!("solve_general"))
        .expect("the solve_general tool");
    let description = tool["description"].as_str().expect("a description");
    assert!(description.contains("@n1"), "{description}");
    let properties = &tool["inputSchema"]["properties"];
    for name in ["expr", "var", "lower", "upper"] {
        assert!(properties[name].is_object(), "{name} in {properties}");
    }
}

#[test]
fn the_instructions_and_the_syntax_resource_describe_the_command_forms() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("instructions present");
    s.notify("notifications/initialized", json!({}));
    for form in [
        "iterate(f, x, x0, n)",
        "iterates(f, x, x0)",
        "solve(eq, x)",
        "factor(u)",
        "expand(u)",
    ] {
        assert!(instructions.contains(form), "{form} in {instructions}");
    }
    assert!(!instructions.contains("not an expression function"));
    let read = s.request(2, "resources/read", json!({"uri": "acas://syntax"}));
    let text = read["result"]["contents"][0]["text"]
        .as_str()
        .expect("a text content");
    for form in ["iterate(", "solve(", "factor(", "expand(", "[]"] {
        assert!(text.contains(form), "{form} in {text}");
    }
}

#[test]
fn the_instructions_and_the_syntax_resource_describe_piecewise() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("instructions present");
    s.notify("notifications/initialized", json!({}));
    assert!(instructions.contains("piecewise(v1, c1"), "{instructions}");
    assert!(instructions.contains("else"), "{instructions}");
    assert!(
        instructions.contains("`plot` draws it case by case"),
        "{instructions}"
    );
    assert!(!instructions.contains("refuses it"), "{instructions}");
    let read = s.request(2, "resources/read", json!({"uri": "acas://syntax"}));
    let text = read["result"]["contents"][0]["text"]
        .as_str()
        .expect("a text content");
    assert!(text.contains("piecewise(v1, c1"), "{text}");
}

#[test]
fn the_instructions_and_the_integrate_tool_describe_the_warning() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("instructions present");
    s.notify("notifications/initialized", json!({}));
    assert!(instructions.contains("warning:"), "{instructions}");
    assert!(instructions.contains("declare"), "{instructions}");
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let integrate = tools
        .iter()
        .find(|t| t["name"] == "integrate")
        .expect("the integrate tool");
    let description = integrate["description"].as_str().expect("a description");
    assert!(description.contains("warning"), "{description}");
    assert!(description.contains("declare"), "{description}");
}

#[test]
fn the_instructions_and_the_declare_tool_describe_the_interval() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("instructions present");
    s.notify("notifications/initialized", json!({}));
    assert!(instructions.contains("(1, inf)"), "{instructions}");
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let declare = tools
        .iter()
        .find(|t| t["name"] == "declare")
        .expect("the declare tool");
    let description = declare["description"].as_str().expect("a description");
    assert!(description.contains("interval"), "{description}");
    assert!(description.contains("(1, inf)"), "{description}");
    let schema = declare["inputSchema"]["properties"]["interval"].to_string();
    assert!(schema.contains("string"), "{schema}");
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
    assert!(text.contains("`steps`"), "{text}");
    assert!(text.contains("transient"), "{text}");
}

/// The needles every instructions text holds about comments, in both modes.
const COMMENT_NEEDLES: [&str; 8] = [
    "Comments:",
    "starts with `\"`",
    "`**bold**`",
    "`*italic*`",
    "`->text<-`",
    "`#n`",
    "empty one",
    "touches the word it marks",
];

#[test]
fn the_instructions_explain_comments_without_a_window() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("instructions present");
    for needle in COMMENT_NEEDLES {
        assert!(
            instructions.contains(needle),
            "instructions lack {needle:?}: {instructions}"
        );
    }
    assert!(
        !instructions.contains("the user watches"),
        "nobody watches a window in headless mode: {instructions}"
    );
}

#[test]
fn the_instructions_say_what_the_engine_tools_reply() {
    let mut s = Server::spawn();
    let init = s.request(1, "initialize", init_params());
    let instructions = init["result"]["instructions"]
        .as_str()
        .expect("instructions present");
    for needle in [
        // The reply of an engine tool has no entry number: `entries` gives it.
        "an engine tool replies only the canonical text",
        "call `entries`",
        // A single solution is a bare equation, not a one-element list.
        "a single solution is the bare equation",
        // The `json` reply names the first entry of the result.
        "names the first entry of the result",
        // Whole-number arguments are JSON numbers.
        "are JSON numbers",
        // A declaration filters `solve`'s solutions, and the last one of a name counts.
        "leaves out the solutions outside",
        "the last one is used",
        // Only `check` gives a verdict.
        "not a verdict",
        // `plot` numbers curves, not entries.
        "count curves, not entries",
        // The solutions of an equation are in the engine's order.
        "not sorted",
        // `substitute` evaluates nothing and replies like `append`.
        "evaluates nothing",
    ] {
        assert!(
            instructions.contains(needle),
            "instructions lack {needle:?}: {instructions}"
        );
    }
}

#[test]
fn the_declare_and_plot_descriptions_carry_the_caveats() {
    let mut s = Server::spawn();
    s.handshake();
    let tools = s.request(2, "tools/list", json!({}));
    let description = |name: &str| -> String {
        tools["result"]["tools"]
            .as_array()
            .expect("a tools array")
            .iter()
            .find(|tool| tool["name"] == json!(name))
            .and_then(|tool| tool["description"].as_str())
            .unwrap_or_else(|| panic!("no {name} description"))
            .to_owned()
    };
    assert!(description("declare").contains("leaves out the solutions outside"));
    assert!(description("plot").contains("curve numbers"));
}

#[test]
fn the_substitute_description_says_what_it_replies() {
    let mut s = Server::spawn();
    s.handshake();
    let tools = s.request(2, "tools/list", json!({}));
    let substitute = tools["result"]["tools"]
        .as_array()
        .expect("a tools array")
        .iter()
        .find(|tool| tool["name"] == json!("substitute"))
        .expect("the substitute tool");
    let description = substitute["description"].as_str().expect("a description");
    // It appends an entry and replies its line (the canonical text only with `transient`),
    // and it evaluates nothing.
    for needle in ["`#n` line", "`transient`", "nothing is evaluated"] {
        assert!(description.contains(needle), "{needle:?} in {description}");
    }
    assert!(!description.contains("LaTeX"), "{description}");
}

#[test]
fn the_start_prompt_and_the_append_description_mention_comments() {
    let mut s = Server::spawn();
    s.handshake();
    let get = s.request(
        2,
        "prompts/get",
        json!({"name": "start_session", "arguments": {}}),
    );
    let text = get["result"]["messages"][0]["content"]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("comment"), "{text}");
    assert!(!text.contains("the user watches"), "{text}");
    let tools = s.request(3, "tools/list", json!({}));
    let append = tools["result"]["tools"]
        .as_array()
        .expect("a tools array")
        .iter()
        .find(|tool| tool["name"] == json!("append"))
        .expect("the append tool");
    let description = append["description"].as_str().expect("a description");
    assert!(description.contains("comment"), "{description}");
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

#[test]
fn screenshot_tool_plot_returns_image_content_with_a_1200x800_png() {
    use base64::Engine as _;
    let mut s = Server::spawn();
    s.handshake();
    let plotted = s.request(
        2,
        "tools/call",
        json!({"name": "plot", "arguments": {"exprs": ["x^2"], "transient": true}}),
    );
    assert_ne!(plotted["result"]["isError"], json!(true), "{plotted}");
    let shot = s.request(
        3,
        "tools/call",
        json!({"name": "screenshot", "arguments": {"target": "plot"}}),
    );
    let result = &shot["result"];
    assert_ne!(result["isError"], json!(true), "{shot}");
    let image = &result["content"][0];
    assert_eq!(image["type"], json!("image"), "{shot}");
    assert_eq!(image["mimeType"], json!("image/png"), "{shot}");
    let data = image["data"].as_str().expect("base64 data");
    let png = base64::engine::general_purpose::STANDARD
        .decode(data)
        .expect("the data is base64");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "the PNG magic bytes");
    assert_eq!(&png[12..16], b"IHDR");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1200);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 800);
}

#[test]
fn screenshot_tool_window_and_entries_are_tool_errors_headless() {
    let mut s = Server::spawn();
    s.handshake();
    for target in ["window", "entries"] {
        let shot = s.request(
            2,
            "tools/call",
            json!({"name": "screenshot", "arguments": {"target": target}}),
        );
        assert_eq!(shot["result"]["isError"], json!(true), "{shot}");
        let text = shot["result"]["content"][0]["text"]
            .as_str()
            .expect("a text block");
        assert!(text.contains("no window"), "{text}");
    }
}

#[test]
fn screenshot_tool_unknown_target_is_a_tool_error() {
    let mut s = Server::spawn();
    s.handshake();
    let shot = s.request(
        2,
        "tools/call",
        json!({"name": "screenshot", "arguments": {"target": "menu"}}),
    );
    assert_eq!(shot["result"]["isError"], json!(true), "{shot}");
    let text = shot["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("unknown screenshot target"), "{text}");
}

#[test]
fn screenshot_advertises_the_target_argument() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let tool = tools
        .iter()
        .find(|t| t["name"] == json!("screenshot"))
        .expect("the screenshot tool");
    let target = &tool["inputSchema"]["properties"]["target"];
    assert_eq!(target["type"], json!("string"), "{tool}");
    let description = target["description"].as_str().unwrap_or_default();
    for word in ["window", "entries", "plot"] {
        assert!(description.contains(word), "{description}");
    }
}

/// Calls the tool `name` with `arguments` on the server.
fn call(s: &mut Server, id: i64, name: &str, arguments: Value) -> Value {
    s.request(
        id,
        "tools/call",
        json!({"name": name, "arguments": arguments}),
    )
}

/// The first text block of a tool result.
fn tool_text(res: &Value) -> &str {
    res["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block")
}

/// The settings block a fresh session lists.
const DEFAULT_SETTINGS: &str = "input_mode = character\n\
     implicit_mul = normal\n\
     domain = real\n\
     angle_unit = radian\n\
     precision = exact\n\
     digits = default\n\
     radix_in = 10\n\
     radix_out = 10\n\
     assumptions = (none)";

#[test]
fn set_setting_advertises_required_name_and_value_and_settings_takes_no_arguments() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let set_setting = tools
        .iter()
        .find(|t| t["name"] == json!("set_setting"))
        .unwrap_or_else(|| panic!("set_setting in {list}"));
    let schema = &set_setting["inputSchema"];
    assert_eq!(
        schema["required"],
        json!(["name", "value"]),
        "{set_setting}"
    );
    assert_eq!(
        schema["properties"]["name"]["type"],
        json!("string"),
        "{set_setting}"
    );
    assert_eq!(
        schema["properties"]["value"]["type"],
        json!("string"),
        "{set_setting}"
    );
    let settings = tools
        .iter()
        .find(|t| t["name"] == json!("settings"))
        .unwrap_or_else(|| panic!("settings in {list}"));
    let schema = &settings["inputSchema"];
    assert!(
        schema
            .get("properties")
            .and_then(Value::as_object)
            .is_none_or(|properties| properties.is_empty()),
        "{settings}"
    );
    assert!(
        schema
            .get("required")
            .and_then(Value::as_array)
            .is_none_or(|required| required.is_empty()),
        "{settings}"
    );
}

#[test]
fn settings_lists_the_default_settings_of_a_fresh_session() {
    let mut s = Server::spawn();
    s.handshake();
    let res = call(&mut s, 2, "settings", json!({}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(tool_text(&res), DEFAULT_SETTINGS, "{res}");
}

#[test]
fn set_setting_input_mode_word_replies_the_changed_line_and_changes_later_parsing() {
    let mut s = Server::spawn();
    s.handshake();
    // Character mode reads `force` as the product f·o·r·c·e.
    let before = call(&mut s, 2, "parse", json!({"expr": "force"}));
    assert_eq!(tool_text(&before), "f*o*r*c*e", "{before}");
    let set = call(
        &mut s,
        3,
        "set_setting",
        json!({"name": "input_mode", "value": "word"}),
    );
    assert_ne!(set["result"]["isError"], json!(true), "{set}");
    assert_eq!(tool_text(&set), "input_mode = word", "{set}");
    // Word mode reads `force` as one name.
    let after = call(&mut s, 4, "parse", json!({"expr": "force"}));
    assert_eq!(tool_text(&after), "force", "{after}");
}

#[test]
fn set_setting_with_an_unknown_name_or_value_is_a_tool_error_and_changes_nothing() {
    let mut s = Server::spawn();
    s.handshake();
    let bad_name = call(
        &mut s,
        2,
        "set_setting",
        json!({"name": "foo", "value": "word"}),
    );
    assert_eq!(bad_name["result"]["isError"], json!(true), "{bad_name}");
    let err = tool_text(&bad_name);
    assert!(err.contains("unknown setting \"foo\""), "{err}");
    assert!(
        err.contains(
            "input_mode, implicit_mul, domain, angle_unit, precision, digits, radix_in or radix_out"
        ),
        "{err}"
    );
    let bad_value = call(
        &mut s,
        3,
        "set_setting",
        json!({"name": "input_mode", "value": "wrd"}),
    );
    assert_eq!(bad_value["result"]["isError"], json!(true), "{bad_value}");
    let err = tool_text(&bad_value);
    assert!(
        err.contains("unknown value \"wrd\" for input_mode"),
        "{err}"
    );
    assert!(err.contains("character, word"), "{err}");
    // Neither request changed a setting.
    let res = call(&mut s, 4, "settings", json!({}));
    assert_eq!(tool_text(&res), DEFAULT_SETTINGS, "{res}");
}

#[test]
fn set_setting_is_one_undo_step_and_a_repeat_changes_nothing() {
    let mut s = Server::spawn();
    s.handshake();
    let set = call(
        &mut s,
        2,
        "set_setting",
        json!({"name": "input_mode", "value": "word"}),
    );
    assert_eq!(tool_text(&set), "input_mode = word", "{set}");
    let undo = call(&mut s, 3, "undo", json!({}));
    assert_ne!(undo["result"]["isError"], json!(true), "{undo}");
    let res = call(&mut s, 4, "settings", json!({}));
    assert!(tool_text(&res).contains("input_mode = character"), "{res}");
    let redo = call(&mut s, 5, "redo", json!({}));
    assert_ne!(redo["result"]["isError"], json!(true), "{redo}");
    let res = call(&mut s, 6, "settings", json!({}));
    assert!(tool_text(&res).contains("input_mode = word"), "{res}");
    // Setting the value the session already has still replies, but records no undo step.
    let again = call(
        &mut s,
        7,
        "set_setting",
        json!({"name": "input_mode", "value": "word"}),
    );
    assert_eq!(tool_text(&again), "input_mode = word", "{again}");
    let undo = call(&mut s, 8, "undo", json!({}));
    assert_ne!(undo["result"]["isError"], json!(true), "{undo}");
    let res = call(&mut s, 9, "settings", json!({}));
    assert!(tool_text(&res).contains("input_mode = character"), "{res}");
    let undo_again = call(&mut s, 10, "undo", json!({}));
    assert_eq!(tool_text(&undo_again), "nothing to undo", "{undo_again}");
}

#[test]
fn only_simplify_advertises_the_trig_argument() {
    let mut s = Server::spawn();
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let find = |name: &str| {
        tools
            .iter()
            .find(|t| t["name"] == json!(name))
            .unwrap_or_else(|| panic!("{name} in {list}"))
    };
    let simplify = find("simplify");
    let trig = simplify["inputSchema"]["properties"]["trig"].to_string();
    for choice in ["auto", "collect", "expand"] {
        assert!(trig.contains(choice), "{trig}");
    }
    let description = simplify["inputSchema"]["properties"]["trig"]["description"]
        .as_str()
        .expect("the trig description");
    assert!(description.contains("sin(x+y)"), "{description}");
    for name in ["expand", "factor"] {
        assert!(
            find(name)["inputSchema"]["properties"]
                .get("trig")
                .is_none(),
            "{name} must not take trig"
        );
    }
    let expand = find("expand")["description"]
        .as_str()
        .expect("a description");
    assert!(expand.contains("trig"), "{expand}");
}

/// `value` without its prose: every string `description` and `title` removed at any depth (an
/// argument that is itself named so is an object and stays), so a snapshot freezes names, types, required arguments and enums but not the wording.
fn without_prose(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, value)| {
                    !(matches!(key.as_str(), "description" | "title") && value.is_string())
                })
                .map(|(key, value)| (key.clone(), without_prose(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_prose).collect()),
        other => other.clone(),
    }
}

/// The server's contract: tool names with their input schemas, the resources and the prompts
/// with their arguments. A change to this snapshot is a change of the public interface.
#[test]
fn the_tool_resource_and_prompt_contract_is_frozen() {
    let mut s = Server::spawn();
    s.handshake();
    let tools = s.request(2, "tools/list", json!({}));
    let resources = s.request(3, "resources/list", json!({}));
    let prompts = s.request(4, "prompts/list", json!({}));
    let mut tools: Vec<Value> = tools["result"]["tools"]
        .as_array()
        .expect("a tools array")
        .iter()
        .map(|tool| json!({"name": tool["name"], "inputSchema": without_prose(&tool["inputSchema"])}))
        .collect();
    tools.sort_by_key(|tool| tool["name"].as_str().unwrap_or_default().to_owned());
    let mut resources: Vec<Value> = resources["result"]["resources"]
        .as_array()
        .expect("a resources array")
        .iter()
        .map(|r| json!({"uri": r["uri"], "mimeType": r["mimeType"]}))
        .collect();
    resources.sort_by_key(|r| r["uri"].as_str().unwrap_or_default().to_owned());
    let mut prompts: Vec<Value> = prompts["result"]["prompts"]
        .as_array()
        .expect("a prompts array")
        .iter()
        .map(|p| json!({"name": p["name"], "arguments": without_prose(&p["arguments"])}))
        .collect();
    prompts.sort_by_key(|p| p["name"].as_str().unwrap_or_default().to_owned());
    let contract = json!({"tools": tools, "resources": resources, "prompts": prompts});
    insta::assert_snapshot!(serde_json::to_string_pretty(&contract).expect("json"));
}
