//! The windowed backend: `akinocas --mcp` with a display serves the tools over a channel to
//! the app, which drains the requests with `update()` each frame and runs the engine itself.
//! These tests drive that path in-process: the server runs on its own thread over a duplex
//! pipe, and the "app" is a receiver loop here running `update()` with a scripted fake engine.
#![cfg(feature = "test-serve")]

use std::sync::mpsc;
use std::time::Duration;

use acas_commands::{Action, AppState, Effect, McpRequest, Registry, update};
use acas_engine::{
    CancelToken, EngineError, EngineOp, EngineOutput, EngineResponse, FakeEngine, SyncRunner,
};
use acas_expr::parser::parse;
use acas_session::Session;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

/// A scripted `Ok` response with these canonical results.
fn ok(results: &[&str]) -> EngineResponse {
    let session = Session::new();
    let context = session.parse_context();
    let results = results
        .iter()
        .map(|text| parse(text, &context).expect("the script parses"))
        .collect();
    Ok(EngineOutput {
        results,
        note: None,
        warning: None,
    })
}

/// The test rig: the MCP server on its own thread over a duplex pipe, and the app side — a
/// request receiver, the app state, and the scripted fake engine — driven step by step from
/// the test thread.
struct Rig {
    /// The protocol client end of the duplex pipe.
    client: DuplexStream,
    /// The runtime the client-end IO runs on (one blocking call per protocol step).
    client_rt: tokio::runtime::Runtime,
    /// The app side's end of the request channel.
    requests: mpsc::Receiver<McpRequest>,
    /// The app→server ping the app's frame loop sends when the session revision changes.
    app_notify: mpsc::Sender<()>,
    /// The app's state the receiver loop updates.
    state: AppState,
    /// The app's command registry.
    registry: Registry,
    /// The scripted engine the receiver loop runs jobs on.
    engine: SyncRunner<FakeEngine>,
}

impl Rig {
    /// Starts the server with the windowed backend and the scripted engine.
    fn new(script: Vec<EngineResponse>) -> Self {
        let (sender, requests) = mpsc::channel::<McpRequest>();
        let (app_notify, notify_rx) = mpsc::channel::<()>();
        let server = acas_mcp::testing::windowed_server(sender, notify_rx);
        let (server_io, client) = tokio::io::duplex(64 * 1024);
        let io = tokio::io::split(server_io);
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("the server runtime starts");
            rt.block_on(acas_mcp::testing::serve_over(server, io))
                .expect("the server serves until the peer closes");
        });
        Self {
            client,
            client_rt: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("the client runtime starts"),
            requests,
            app_notify,
            state: AppState::new(),
            registry: Registry::builtin(),
            engine: SyncRunner::new(FakeEngine::with_responses(script)),
        }
    }

    /// Writes one JSON-RPC message as a line.
    fn send(&mut self, message: Value) {
        let mut line = serde_json::to_string(&message).expect("json");
        line.push('\n');
        self.client_rt
            .block_on(self.client.write_all(line.as_bytes()))
            .expect("write");
    }

    /// Reads one reply line.
    fn reply(&mut self) -> Value {
        let mut line = Vec::new();
        self.client_rt.block_on(async {
            loop {
                let mut byte = [0u8; 1];
                let read = self.client.read(&mut byte).await.expect("read");
                assert!(read > 0, "the server closed the pipe");
                line.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
        });
        serde_json::from_slice(&line).expect("the reply line is one JSON value")
    }

    /// Waits up to `secs` for a protocol line `pred` accepts, skipping the others; None on
    /// timeout — so a missing notification fails the test instead of hanging it.
    fn await_line(&mut self, secs: u64, pred: impl Fn(&Value) -> bool) -> Option<Value> {
        let deadline = std::time::Instant::now() + Duration::from_secs(secs);
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let read = self.client_rt.block_on(async {
                // The timeout is created inside the runtime: a Sleep needs a reactor.
                tokio::time::timeout(remaining, async {
                    let mut line = Vec::new();
                    loop {
                        let mut byte = [0u8; 1];
                        let read = self.client.read(&mut byte).await.expect("read");
                        assert!(read > 0, "the server closed the pipe");
                        line.push(byte[0]);
                        if byte[0] == b'\n' {
                            break;
                        }
                    }
                    line
                })
                .await
            });
            let Ok(line) = read else {
                return None;
            };
            let value: Value = serde_json::from_slice(&line).expect("one JSON value per line");
            if pred(&value) {
                return Some(value);
            }
        }
    }

    /// Sends a request and reads its reply.
    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        self.reply()
    }

    /// Performs the handshake up to `notifications/initialized`.
    fn handshake(&mut self) {
        self.request(
            1,
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "windowed-test", "version": "0.0.0"}
            }),
        );
        self.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}}));
    }

    /// Sends a `tools/call`, waits for the request to reach the app side, drains it there
    /// (running any engine job on the fake), and returns the protocol reply.
    fn call(&mut self, id: i64, name: &str, arguments: Value) -> Value {
        self.send(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments}
        }));
        let request = self
            .requests
            .recv_timeout(Duration::from_secs(10))
            .expect("the tool call reaches the app as a request");
        self.drain(request);
        self.reply()
    }

    /// Sends a protocol request that the server forwards to the app (like `resources/read`
    /// of the entries resource), drains the request app-side, and returns the reply.
    fn request_app(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let request = self
            .requests
            .recv_timeout(Duration::from_secs(10))
            .expect("the request reaches the app");
        self.drain(request);
        self.reply()
    }

    /// The app side's drain of one request: `update()` applies it and the returned effects run
    /// here — an engine job runs on the fake and its answer goes back as `EngineDone`.
    fn drain(&mut self, request: McpRequest) {
        let mut effects = update(&mut self.state, &self.registry, Action::Mcp(request));
        loop {
            let mut run = None;
            for effect in effects.drain(..) {
                match effect {
                    Effect::RunEngine(job, request) => run = Some((job, request)),
                    Effect::CancelEngine(_) => {}
                    other => panic!("an MCP request returned a UI effect: {other:?}"),
                }
            }
            let Some((job, request)) = run else {
                break;
            };
            let cancel = CancelToken::new();
            let response = self.engine.run(&request, &cancel);
            effects = update(
                &mut self.state,
                &self.registry,
                Action::EngineDone(job, response),
            );
        }
    }

    /// The first text block of a tool result.
    fn text(res: &Value) -> &str {
        res["result"]["content"][0]["text"]
            .as_str()
            .expect("a text block")
    }
}

#[test]
fn tools_list_has_all_the_tools_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let list = rig.request(2, "tools/list", json!({}));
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
fn simplify_crosses_the_channel_and_runs_the_app_engine() {
    let mut rig = Rig::new(vec![ok(&["5*x"])]);
    rig.handshake();
    let res = rig.call(2, "simplify", json!({"expr": "2x+3x", "format": "text"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("5*x"), "{res}");
    // With `format: "text"` a second content block carries the LaTeX form.
    assert!(
        res["result"]["content"][1]["text"]
            .as_str()
            .expect("a latex block")
            .contains('x'),
        "{res}"
    );
    // The request the app ran carries the tool's default time limit.
    let requests = rig.engine.engine().requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(
        matches!(requests[0].op, EngineOp::Simplify { .. }),
        "{requests:?}"
    );
    assert_eq!(requests[0].time_limit_ms, 60_000, "{requests:?}");
}

#[test]
fn the_time_limit_is_overridable_per_call_over_the_channel() {
    let mut rig = Rig::new(vec![ok(&["1"])]);
    rig.handshake();
    rig.call(2, "simplify", json!({"expr": "1", "time_limit_ms": 5000}));
    assert_eq!(rig.engine.engine().requests()[0].time_limit_ms, 5000);
}

#[test]
fn append_and_entries_round_trip_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(2, "append", json!({"expr": "38*42"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("#1"), "{res}");
    assert!(Rig::text(&res).contains("38*42"), "{res}");
    let res = rig.call(3, "entries", json!({}));
    assert!(Rig::text(&res).contains("#1"), "{res}");
    assert!(Rig::text(&res).contains("38*42"), "{res}");
    assert!(rig.engine.engine().requests().is_empty(), "no engine job");
}

#[test]
fn a_leading_quote_in_append_makes_a_comment_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    rig.call(2, "append", json!({"expr": "x^2"}));
    let res = rig.call(3, "append", json!({"expr": "\"see #1"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("#2: see #1"), "{res}");
    let res = rig.call(4, "append", json!({"expr": "\""}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("empty comment"), "{res}");
    assert!(rig.engine.engine().requests().is_empty(), "no engine job");
}

/// The initialize reply's instructions over the channel.
fn initialize_instructions(rig: &mut Rig) -> String {
    let init = rig.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "windowed-test", "version": "0.0.0"}
        }),
    );
    init["result"]["instructions"]
        .as_str()
        .expect("instructions present")
        .to_owned()
}

#[test]
fn the_windowed_instructions_explain_and_encourage_comments() {
    let mut rig = Rig::new(vec![]);
    let instructions = initialize_instructions(&mut rig);
    for needle in [
        "Comments:",
        "starts with `\"`",
        "`**bold**`",
        "`*italic*`",
        "`->text<-`",
        "`#n`",
        "empty one",
        "touches the word it marks",
        "the user watches the entries and plots",
        "short heading comment",
        "do not comment every entry",
    ] {
        assert!(
            instructions.contains(needle),
            "instructions lack {needle:?}: {instructions}"
        );
    }
}

#[test]
fn the_windowed_start_prompt_encourages_comments() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let get = rig.request(
        2,
        "prompts/get",
        json!({"name": "start_session", "arguments": {}}),
    );
    let text = get["result"]["messages"][0]["content"]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("comment"), "{text}");
    assert!(text.contains("the user watches"), "{text}");
}

#[test]
fn an_engine_result_lands_as_an_app_entry_and_sn_resolves() {
    let mut rig = Rig::new(vec![ok(&["5*x"]), ok(&["5*x + 1"])]);
    rig.handshake();
    let res = rig.call(2, "simplify", json!({"expr": "2x+3x"}));
    assert!(Rig::text(&res).contains("5*x"), "{res}");
    let res = rig.call(3, "entries", json!({}));
    assert!(Rig::text(&res).contains("#1"), "{res}");
    assert!(Rig::text(&res).contains("5*x"), "{res}");
    rig.call(4, "simplify", json!({"expr": "#1 + 1"}));
    let requests = rig.engine.engine().requests();
    assert_eq!(requests.len(), 2, "{requests:?}");
    let EngineOp::Simplify { expr, .. } = &requests[1].op else {
        panic!("a Simplify: {requests:?}")
    };
    assert_eq!(
        acas_expr::print_canonical(expr),
        "5*x + 1",
        "#1 resolved through the app's session"
    );
}

#[test]
fn substitute_runs_in_the_tree_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(
        2,
        "substitute",
        json!({"expr": "x + 1", "pairs": [["x", "2"]]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("2 + 1"), "{res}");
    assert!(rig.engine.engine().requests().is_empty(), "no engine job");
}

#[test]
fn parse_returns_the_forms_over_the_channel_without_an_engine_job() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(2, "parse", json!({"expr": "x^2 + 1"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let content = res["result"]["content"].as_array().expect("blocks");
    assert_eq!(content.len(), 3, "{res}");
    let mathml = content[2]["text"].as_str().expect("a mathml block");
    assert!(mathml.starts_with("<math"), "{mathml}");
    assert!(rig.state.session.entries().is_empty());
    assert!(rig.engine.engine().requests().is_empty(), "no engine job");
}

#[test]
fn plot_returns_svg_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(2, "plot", json!({"exprs": ["x^2"], "format": "text"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("curve #1"), "{res}");
    let svg = res["result"]["content"][1]["text"]
        .as_str()
        .expect("an svg block");
    assert!(svg.contains("<svg"), "{res}");
    assert!(svg.contains("<path class=\"curve\""), "{res}");
    // The plotted expression lands as an entry, as plotting a typed entry in the window does.
    assert_eq!(rig.state.session.entries().len(), 1);
}

#[test]
fn plot_set_view_writes_the_session_view_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(
        2,
        "plot",
        json!({"exprs": ["x^2"], "xmin": -10.0, "xmax": 10.0, "ymin": -100.0, "ymax": 200.0, "set_view": true}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let view = rig.state.session.plot_view();
    assert_eq!(view.x, (-10.0, 10.0), "{view:?}");
    assert_eq!(view.y, (-100.0, 200.0), "{view:?}");
}

#[test]
fn transient_plot_over_the_channel_adds_no_entry() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(2, "plot", json!({"exprs": ["x^2"], "transient": true}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("transient plot: x^2"), "{res}");
    assert_eq!(rig.state.session.curves().len(), 1);
    assert!(rig.state.session.entries().is_empty());
}

#[test]
fn an_engine_error_is_a_tool_error_over_the_channel() {
    let mut rig = Rig::new(vec![Err(EngineError::Math("boom".to_owned().into()))]);
    rig.handshake();
    let res = rig.call(2, "simplify", json!({"expr": "x"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("boom"), "{res}");
}

#[test]
fn resources_and_prompts_are_served_over_the_windowed_backend() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let list = rig.request(2, "resources/list", json!({}));
    let resources = list["result"]["resources"]
        .as_array()
        .expect("a resources array");
    let mut uris: Vec<&str> = resources
        .iter()
        .map(|r| r["uri"].as_str().expect("a uri"))
        .collect();
    uris.sort_unstable();
    assert_eq!(uris, ["acas://entries", "acas://syntax"], "{list}");
    let read = rig.request(3, "resources/read", json!({"uri": "acas://syntax"}));
    let text = read["result"]["contents"][0]["text"]
        .as_str()
        .expect("a text content");
    assert!(text.contains("Input syntax"), "{read}");
    let prompts = rig.request(4, "prompts/list", json!({}));
    let names: Vec<&str> = prompts["result"]["prompts"]
        .as_array()
        .expect("a prompts array")
        .iter()
        .map(|p| p["name"].as_str().expect("a prompt name"))
        .collect();
    assert_eq!(names, ["start_session"], "{prompts}");
    let get = rig.request(
        5,
        "prompts/get",
        json!({"name": "start_session", "arguments": {}}),
    );
    let messages = get["result"]["messages"]
        .as_array()
        .expect("a messages array");
    assert!(!messages.is_empty(), "{get}");
}

#[test]
fn json_format_adds_structured_content_over_the_channel() {
    let mut rig = Rig::new(vec![ok(&["-1/2"])]);
    rig.handshake();
    let res = rig.call(
        2,
        "limit",
        json!({"expr": "(1-x)/(2x)", "var": "x", "at": "inf", "format": "json"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["entry"], json!("#1"), "{res}");
    assert_eq!(sc["canonical"], json!("-1/2"), "{res}");
    assert!(
        sc["mathml"].as_str().expect("mathml").starts_with("<math"),
        "{res}"
    );
    // The text is the compact block and the result landed as an entry.
    assert_eq!(
        res["result"]["content"].as_array().expect("blocks").len(),
        1,
        "{res}"
    );
    assert_eq!(rig.state.session.entries().len(), 1, "the result landed");
}

#[test]
fn the_default_format_has_no_structured_content_over_the_channel() {
    let mut rig = Rig::new(vec![ok(&["5*x"])]);
    rig.handshake();
    let res = rig.call(2, "simplify", json!({"expr": "2x+3x"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(res["result"].get("structuredContent").is_none(), "{res}");
    assert_eq!(
        res["result"]["content"].as_array().expect("blocks").len(),
        1,
        "{res}"
    );
}

#[test]
fn json_format_on_plot_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(2, "plot", json!({"exprs": ["x^2"], "format": "json"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("curve #1"), "{res}");
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["curves"], json!(["#1"]), "{res}");
    assert_eq!(sc["exprs"], json!(["x^2"]), "{res}");
    assert!(sc["svg"].as_str().expect("svg").contains("<svg"), "{res}");
}

#[test]
fn a_parse_error_is_a_tool_error_over_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(2, "simplify", json!({"expr": "2+"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(!Rig::text(&res).is_empty(), "{res}");
    assert!(rig.engine.engine().requests().is_empty(), "no engine job");
}

#[test]
fn undo_and_redo_cross_the_channel() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let res = rig.call(2, "append", json!({"expr": "x^2"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = rig.call(3, "undo", json!({}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(rig.state.session.entries().is_empty(), "the entry is gone");
    let res = rig.call(4, "undo", json!({}));
    assert_eq!(Rig::text(&res), "nothing to undo", "{res}");
    let res = rig.call(5, "redo", json!({}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Rig::text(&res).contains("#1"), "{res}");
    assert_eq!(rig.state.session.entries().len(), 1);
}

#[test]
fn a_subscribed_client_is_notified_when_the_app_session_changes() {
    let mut rig = Rig::new(vec![]);
    rig.handshake();
    let sub = rig.request(2, "resources/subscribe", json!({"uri": "acas://entries"}));
    assert!(sub["result"].is_object(), "{sub}");
    let res = rig.call(3, "append", json!({"expr": "x^2"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    // The app's frame loop pings the server when the session revision changed.
    rig.app_notify.send(()).expect("the ping goes through");
    let note = rig
        .await_line(5, |line| {
            line["method"] == json!("notifications/resources/updated")
        })
        .expect("the resources/updated notification arrives");
    assert_eq!(note["params"]["uri"], json!("acas://entries"), "{note}");
    // Reading the resource now returns the new entry, as a JSON array of lines. The read
    // goes through the backend, so like a tool call it reaches the app as a request.
    let read = rig.request_app(4, "resources/read", json!({"uri": "acas://entries"}));
    let text = read["result"]["contents"][0]["text"]
        .as_str()
        .expect("a text content");
    let lines: Vec<&str> = serde_json::from_str(text).expect("a JSON array of lines");
    assert_eq!(lines.len(), 1, "{text}");
    assert!(lines[0].contains("#1"), "{text}");
    assert!(lines[0].contains("x^2"), "{text}");
}
