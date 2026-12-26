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
    dir: tempfile::TempDir,
}

/// A scripted `Ok` response with these canonical results.
fn ok_script(results: &[&str]) -> Value {
    json!([{"Ok": {"results": results, "note": null}}])
}

impl Server {
    /// Spawns the serve binary with `script` (a JSON array of responses) as its fake engine.
    fn spawn(script: Value) -> Self {
        let dir = tempfile::tempdir().unwrap();
        Self::spawn_with(script, dir, false)
    }

    /// Spawns the serve binary with `dir` as its working directory — for the save/open path
    /// policy, which allows only paths under the server's CWD.
    fn spawn_in_cwd(script: Value, dir: tempfile::TempDir) -> Self {
        Self::spawn_with(script, dir, true)
    }

    fn spawn_with(script: Value, dir: tempfile::TempDir, set_cwd: bool) -> Self {
        let script_path = dir.path().join("script.json");
        std::fs::write(&script_path, serde_json::to_string(&script).unwrap()).unwrap();
        let record = dir.path().join("record.json");
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_acas-mcp-serve"));
        cmd.env("ACAS_MCP_FAKE", &script_path)
            .env("ACAS_MCP_RECORD", &record)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if set_cwd {
            cmd.current_dir(dir.path());
        }
        let mut child = cmd.spawn().expect("the server binary starts");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        Self {
            child,
            stdin: Some(stdin),
            lines: BufReader::new(stdout),
            record,
            dir,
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
fn simplify_returns_one_canonical_block_by_default() {
    let mut s = Server::spawn(ok_script(&["5*x"]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "2x+3x"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let content = res["result"]["content"].as_array().expect("blocks");
    assert_eq!(content.len(), 1, "{res}");
    assert_eq!(Server::text(&res), "5*x", "{res}");
    let (code, record) = s.finish();
    assert_eq!(code, Some(0));
    assert_eq!(record[0]["time_limit_ms"], json!(60_000), "{record}");
    assert!(record[0]["op"].get("Simplify").is_some(), "{record}");
}

#[test]
fn format_text_returns_the_canonical_block_then_the_latex_block() {
    let mut s = Server::spawn(ok_script(&["5*x"]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "2x+3x", "format": "text"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let content = res["result"]["content"].as_array().expect("blocks");
    assert_eq!(content.len(), 2, "{res}");
    assert_eq!(Server::text(&res), "5*x", "{res}");
    let latex = content[1]["text"].as_str().expect("a latex block");
    assert!(latex.contains('x'), "{res}");
    s.finish();
}

#[test]
fn format_compact_is_the_default_spelled_out() {
    let mut s = Server::spawn(ok_script(&["5*x"]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "2x+3x", "format": "compact"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        res["result"]["content"].as_array().expect("blocks").len(),
        1,
        "{res}"
    );
    assert!(res["result"].get("structuredContent").is_none(), "{res}");
    s.finish();
}

#[test]
fn a_compact_reply_with_several_results_is_one_block_with_a_line_each() {
    let mut s = Server::spawn(ok_script(&["x = -2", "x = 2"]));
    s.handshake();
    let res = s.call(2, "solve", json!({"expr": "x^2 = 4"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        res["result"]["content"].as_array().expect("blocks").len(),
        1,
        "{res}"
    );
    assert_eq!(Server::text(&res), "x = -2\nx = 2", "{res}");
    s.finish();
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
fn the_evaluation_order_is_overridable_per_call() {
    let script = json!([
        {"Ok": {"results": ["2"], "note": null}},
        {"Ok": {"results": ["2"], "note": null}},
        {"Ok": {"results": ["2"], "note": null}}
    ]);
    let mut s = Server::spawn(script);
    s.handshake();
    s.call(2, "simplify", json!({"expr": "1+1"}));
    s.call(
        3,
        "simplify",
        json!({"expr": "1+1", "evaluation_order": "innermost_first"}),
    );
    s.call(
        4,
        "expand",
        json!({"expr": "1+1", "evaluation_order": "whole"}),
    );
    let (_, record) = s.finish();
    assert_eq!(record[0]["order"], json!("whole"), "{record}");
    assert_eq!(record[1]["order"], json!("innermost_first"), "{record}");
    assert_eq!(record[2]["order"], json!("whole"), "{record}");
}

#[test]
fn an_unknown_evaluation_order_is_refused() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "simplify",
        json!({"expr": "1+1", "evaluation_order": "sideways"}),
    );
    assert!(
        res.get("error").is_some() || res["result"]["isError"] == json!(true),
        "{res}"
    );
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
fn parse_returns_the_three_forms_without_an_engine_job() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "parse", json!({"expr": "(2x+3)^3*(3x-2)^2/(x^5+5)"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let content = res["result"]["content"].as_array().expect("blocks");
    assert_eq!(content.len(), 3, "{res}");
    let canonical = content[0]["text"].as_str().expect("a canonical block");
    assert!(canonical.contains('x'), "{canonical}");
    let latex = content[1]["text"].as_str().expect("a latex block");
    assert!(latex.contains('x'), "{latex}");
    let mathml = content[2]["text"].as_str().expect("a mathml block");
    assert!(mathml.starts_with("<math"), "{mathml}");
    // Nothing was appended: the session is still empty.
    let res = s.call(3, "entries", json!({}));
    assert_eq!(Server::text(&res), "", "{res}");
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

#[test]
fn parse_with_a_syntax_error_is_a_tool_error_and_adds_nothing() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "parse", json!({"expr": "(1 - x"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(!Server::text(&res).is_empty(), "{res}");
    let res = s.call(3, "entries", json!({}));
    assert_eq!(Server::text(&res), "", "{res}");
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

// ---------------------------------------------------------------- structured replies (format: "json")

#[test]
fn json_format_adds_structured_content_to_an_engine_tool() {
    let mut s = Server::spawn(ok_script(&["-1/2"]));
    s.handshake();
    let res = s.call(
        2,
        "limit",
        json!({"expr": "(1-x)/(2x)", "var": "x", "at": "inf", "format": "json"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    // The text block is the compact one: canonical only; the LaTeX is in the structured content.
    let content = res["result"]["content"].as_array().expect("blocks");
    assert_eq!(content.len(), 1, "{res}");
    assert!(
        content[0]["text"].as_str().unwrap().contains("-1/2"),
        "{res}"
    );
    // The structured content carries the entry reference and all printed forms.
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["entry"], json!("#1"), "{res}");
    assert_eq!(sc["canonical"], json!("-1/2"), "{res}");
    assert!(!sc["latex"].as_str().expect("latex").is_empty(), "{res}");
    assert!(
        sc["mathml"].as_str().expect("mathml").starts_with("<math"),
        "{res}"
    );
    // The result still landed as an entry.
    let res = s.call(3, "entries", json!({}));
    assert!(Server::text(&res).contains("#1"), "{res}");
    s.finish();
}

#[test]
fn a_warning_is_a_line_after_the_answer_in_the_compact_reply() {
    let script =
        json!([{"Ok": {"results": ["b - a"], "note": null, "warning": "check the bounds"}}]);
    let mut s = Server::spawn(script);
    s.handshake();
    let res = s.call(
        2,
        "integrate",
        json!({"expr": "x^n", "var": "x", "lower": "a", "upper": "b"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        Server::text(&res),
        "b - a\nwarning: check the bounds",
        "{res}"
    );
    s.finish();
}

#[test]
fn the_json_reply_carries_the_warning_and_null_without_one() {
    let script = json!([
        {"Ok": {"results": ["b - a"], "note": null, "warning": "check the bounds"}},
        {"Ok": {"results": ["2"], "note": null}}
    ]);
    let mut s = Server::spawn(script);
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "x", "format": "json"}));
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["warning"], json!("check the bounds"), "{res}");
    assert_eq!(
        sc["canonical"],
        json!("b - a\nwarning: check the bounds"),
        "{res}"
    );
    let res = s.call(3, "simplify", json!({"expr": "y", "format": "json"}));
    assert_eq!(
        res["result"]["structuredContent"]["warning"],
        json!(null),
        "{res}"
    );
    s.finish();
}

#[test]
fn json_format_joins_multiple_results_with_newlines() {
    let mut s = Server::spawn(ok_script(&["1", "2"]));
    s.handshake();
    let res = s.call(2, "solve", json!({"expr": "x^2 = 4", "format": "json"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["canonical"], json!("1\n2"), "{res}");
    assert_eq!(sc["entry"], json!("#1"), "{res}");
    // Both results landed as entries.
    let res = s.call(3, "entries", json!({}));
    assert!(Server::text(&res).contains("#2"), "{res}");
    s.finish();
}

#[test]
fn the_default_format_has_no_structured_content() {
    let script = json!([
        {"Ok": {"results": ["5*x"], "note": null}},
        {"Ok": {"results": ["5*x"], "note": null}}
    ]);
    let mut s = Server::spawn(script);
    s.handshake();
    // No `format` at all.
    let res = s.call(2, "simplify", json!({"expr": "2x+3x"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(res["result"].get("structuredContent").is_none(), "{res}");
    assert_eq!(
        res["result"]["content"].as_array().expect("blocks").len(),
        1,
        "{res}"
    );
    // An explicit `text` is the same as the default.
    let res = s.call(3, "simplify", json!({"expr": "2x+3x", "format": "text"}));
    assert!(res["result"].get("structuredContent").is_none(), "{res}");
    s.finish();
}

#[test]
fn an_unknown_format_is_a_params_error_and_runs_no_job() {
    let mut s = Server::spawn(ok_script(&["x"]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "x", "format": "bogus"}));
    assert_eq!(res["error"]["code"], json!(-32602), "{res}");
    let message = res["error"]["message"].as_str().expect("a message");
    for choice in ["compact", "text", "json"] {
        assert!(message.contains(choice), "{message}");
    }
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

#[test]
fn json_format_on_plot_returns_curves_exprs_and_svg() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "plot", json!({"exprs": ["x^2"], "format": "json"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    // The text is the compact one, the curve line alone; the SVG is in the structured content.
    assert!(Server::text(&res).contains("curve #1"), "{res}");
    assert_eq!(
        res["result"]["content"].as_array().expect("blocks").len(),
        1,
        "{res}"
    );
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["curves"], json!(["#1"]), "{res}");
    assert_eq!(sc["exprs"], json!(["x^2"]), "{res}");
    assert!(sc["svg"].as_str().expect("svg").contains("<svg"), "{res}");
    // The plotted expression still landed as an entry.
    let res = s.call(3, "entries", json!({}));
    assert!(Server::text(&res).contains("#1"), "{res}");
    s.finish();
}

// ---------------------------------------------------------------- session tools

#[test]
fn append_entry_and_entries_list_the_session() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "append", json!({"expr": "38*42"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("#1"), "{res}");
    assert!(Server::text(&res).contains("38*42"), "{res}");
    let res = s.call(3, "entry", json!({"n": 1}));
    assert!(Server::text(&res).contains("#1"), "{res}");
    assert!(Server::text(&res).contains("38*42"), "{res}");
    let res = s.call(4, "entries", json!({}));
    assert!(Server::text(&res).contains("#1"), "{res}");
    assert!(Server::text(&res).contains("38*42"), "{res}");
    s.finish();
}

#[test]
fn engine_results_land_as_entries_and_sn_references_work() {
    let mut s = Server::spawn(json!([
        {"Ok": {"results": ["5*x"], "note": null}},
        {"Ok": {"results": ["5*x + 1"], "note": null}}
    ]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "2x+3x"}));
    assert!(Server::text(&res).contains("5*x"), "{res}");
    let res = s.call(3, "entries", json!({}));
    assert!(Server::text(&res).contains("#1"), "{res}");
    assert!(Server::text(&res).contains("5*x"), "{res}");
    // #1 in a later call resolves to the entry's expression.
    s.call(4, "simplify", json!({"expr": "#1 + 1"}));
    let (_, record) = s.finish();
    assert_eq!(
        record[1]["op"]["Simplify"]["expr"],
        json!("5*x + 1"),
        "{record}"
    );
}

#[test]
fn define_then_simplify_sees_the_definition() {
    let mut s = Server::spawn(ok_script(&["9"]));
    s.handshake();
    let res = s.call(2, "define", json!({"lhs": "f(x)", "rhs": "x^2"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(3, "simplify", json!({"expr": "f(3)"}));
    assert!(Server::text(&res).contains('9'), "{res}");
    let (_, record) = s.finish();
    let defs = record[0]["env"]["defs"].as_array().expect("definitions");
    assert_eq!(defs.len(), 1, "{record}");
    assert_eq!(
        record[0]["op"]["Simplify"]["expr"],
        json!("f(3)"),
        "{record}"
    );
}

#[test]
fn check_resolves_entry_references() {
    let mut s = Server::spawn(ok_script(&["1596 = 1596"]));
    s.handshake();
    s.call(2, "append", json!({"expr": "38*42"}));
    let res = s.call(3, "check", json!({"expr": "#1 = 1596"}));
    assert!(Server::text(&res).contains("1596 = 1596"), "{res}");
    let (_, record) = s.finish();
    assert_eq!(record[0]["op"]["Check"], json!("38*42 = 1596"), "{record}");
}

#[test]
fn declare_adds_an_assumption_to_the_next_request() {
    let mut s = Server::spawn(ok_script(&["x"]));
    s.handshake();
    let res = s.call(2, "declare", json!({"name": "x", "domain": "positive"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    s.call(3, "simplify", json!({"expr": "x"}));
    let (_, record) = s.finish();
    assert_eq!(
        record[0]["settings"]["assumptions"],
        json!([{"var": "x", "domain": "Positive"}]),
        "{record}"
    );
}

#[test]
fn declare_with_an_interval_adds_the_bounds_to_the_next_request() {
    for (domain, interval, assumptions) in [
        (
            "real",
            "(1, inf)",
            json!([{"var": "b", "domain": {"Above": {"bound": "1", "closed": false}}}]),
        ),
        (
            "real",
            "(-inf, 5]",
            json!([{"var": "b", "domain": {"Below": {"bound": "5", "closed": true}}}]),
        ),
        (
            "real",
            "[0.5, 2]",
            json!([
                {"var": "b", "domain": {"Above": {"bound": "1/2", "closed": true}}},
                {"var": "b", "domain": {"Below": {"bound": "2", "closed": true}}},
            ]),
        ),
        (
            "integer",
            "[1, inf)",
            json!([
                {"var": "b", "domain": "Integer"},
                {"var": "b", "domain": {"Above": {"bound": "1", "closed": true}}},
            ]),
        ),
        // The five zero-bounded intervals keep their sign.
        (
            "real",
            "(0, inf)",
            json!([{"var": "b", "domain": "Positive"}]),
        ),
    ] {
        let mut s = Server::spawn(ok_script(&["b"]));
        s.handshake();
        let res = s.call(
            2,
            "declare",
            json!({"name": "b", "domain": domain, "interval": interval}),
        );
        assert_ne!(res["result"]["isError"], json!(true), "{interval}: {res}");
        s.call(3, "simplify", json!({"expr": "b"}));
        let (_, record) = s.finish();
        assert_eq!(
            record[0]["settings"]["assumptions"], assumptions,
            "{interval}"
        );
    }
}

#[test]
fn declare_with_an_interval_replies_the_entry() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "declare",
        json!({"name": "b", "domain": "real", "interval": "(1, ∞)"}),
    );
    assert!(Server::text(&res).contains("b :∈ Real (1, inf)"), "{res}");
    s.finish();
}

#[test]
fn declare_refuses_a_bad_interval_and_adds_nothing() {
    for (domain, interval) in [
        ("real", "(1, 0)"),
        ("real", "(a, 2)"),
        ("real", "[1, inf]"),
        ("real", "1, 2"),
        ("real", ""),
        // An interval goes with Real or Integer only.
        ("complex", "(1, inf)"),
        ("positive", "(1, inf)"),
        ("nonpositive", "(-inf, -1)"),
    ] {
        let mut s = Server::spawn(json!([]));
        s.handshake();
        let res = s.call(
            2,
            "declare",
            json!({"name": "b", "domain": domain, "interval": interval}),
        );
        assert_eq!(
            res["result"]["isError"],
            json!(true),
            "{domain} {interval}: {res}"
        );
        assert!(
            Server::text(&res).contains("interval"),
            "{domain} {interval}: {res}"
        );
        let res = s.call(3, "entries", json!({}));
        assert!(
            !Server::text(&res).contains("#1"),
            "{domain} {interval}: {res}"
        );
        s.finish();
    }
}

#[test]
fn reset_clears_the_session() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    s.call(2, "append", json!({"expr": "1"}));
    let res = s.call(3, "reset", json!({}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(4, "entries", json!({}));
    assert!(!Server::text(&res).contains("#1"), "{res}");
    let res = s.call(5, "entry", json!({"n": 1}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    s.finish();
}

#[test]
fn steps_mentions_the_tool_and_the_source_entries() {
    let mut s = Server::spawn(ok_script(&["-1/2"]));
    s.handshake();
    s.call(2, "append", json!({"expr": "x^2"}));
    let res = s.call(3, "limit", json!({"expr": "#1+1", "var": "x", "at": "inf"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let steps = s.call(4, "steps", json!({"n": 2}));
    assert_ne!(steps["result"]["isError"], json!(true), "{steps}");
    let text = Server::text(&steps);
    assert!(text.contains("#2: -1/2"), "{text}");
    assert!(text.contains("from: limit(#1)"), "{text}");
    s.finish();
}

#[test]
fn entry_of_an_unknown_position_is_a_tool_error() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "entry", json!({"n": 9}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    s.finish();
}

#[test]
fn append_with_a_parse_error_is_a_tool_error_and_adds_nothing() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "append", json!({"expr": "2+"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(!Server::text(&res).is_empty(), "{res}");
    let res = s.call(3, "entries", json!({}));
    assert!(!Server::text(&res).contains("#1"), "{res}");
    s.finish();
}

// ---------------------------------------------------------------- calculus wrappers

/// Asserts the single recorded request is a Simplify of `expected` (canonical text).
fn assert_simplify_of(record: &Value, expected: &str) {
    assert_eq!(
        record[0]["op"]["Simplify"]["expr"],
        json!(expected),
        "{record}"
    );
}

#[test]
fn derivative_builds_the_diff_node_and_runs_simplify() {
    let mut s = Server::spawn(ok_script(&["3*x^2"]));
    s.handshake();
    let res = s.call(2, "derivative", json!({"expr": "x^3", "var": "x"}));
    assert!(Server::text(&res).contains("3*x^2"), "{res}");
    let (_, record) = s.finish();
    assert_simplify_of(&record, "diff(x^3, x)");
}

#[test]
fn derivative_with_an_order() {
    let mut s = Server::spawn(ok_script(&["6*x"]));
    s.handshake();
    s.call(
        2,
        "derivative",
        json!({"expr": "x^3", "var": "x", "order": 2}),
    );
    let (_, record) = s.finish();
    assert_simplify_of(&record, "diff(x^3, x, 2)");
}

#[test]
fn integrate_builds_the_integral_node_indefinite_and_definite() {
    let mut s = Server::spawn(json!([
        {"Ok": {"results": ["x^2"], "note": null}},
        {"Ok": {"results": ["1"], "note": null}}
    ]));
    s.handshake();
    let res = s.call(2, "integrate", json!({"expr": "2x", "var": "x"}));
    assert!(Server::text(&res).contains("x^2"), "{res}");
    s.call(
        3,
        "integrate",
        json!({"expr": "2x", "var": "x", "lower": "0", "upper": "1"}),
    );
    let (_, record) = s.finish();
    assert_eq!(
        record[0]["op"]["Simplify"]["expr"],
        json!("int(2*x, x)"),
        "{record}"
    );
    assert_eq!(
        record[1]["op"]["Simplify"]["expr"],
        json!("int(2*x, x, 0, 1)"),
        "{record}"
    );
}

#[test]
fn sum_builds_the_sum_node_with_both_bounds() {
    let mut s = Server::spawn(ok_script(&["55"]));
    s.handshake();
    let res = s.call(
        2,
        "sum",
        json!({"expr": "k^2", "var": "k", "lower": "1", "upper": "5"}),
    );
    assert!(Server::text(&res).contains("55"), "{res}");
    let (_, record) = s.finish();
    assert_simplify_of(&record, "sum(k^2, k, 1, 5)");
}

#[test]
fn prod_builds_the_product_node_with_both_bounds() {
    let mut s = Server::spawn(ok_script(&["120"]));
    s.handshake();
    let res = s.call(
        2,
        "prod",
        json!({"expr": "k", "var": "k", "lower": "1", "upper": "5"}),
    );
    assert!(Server::text(&res).contains("120"), "{res}");
    let (_, record) = s.finish();
    assert_simplify_of(&record, "prod(k, k, 1, 5)");
}

#[test]
fn sum_and_prod_resolve_a_hash_n_bound_against_the_entries() {
    let mut s = Server::spawn(json!([
        {"Ok": {"results": ["55"], "note": null}},
        {"Ok": {"results": ["120"], "note": null}}
    ]));
    s.handshake();
    s.call(2, "append", json!({"expr": "5"}));
    let res = s.call(
        3,
        "sum",
        json!({"expr": "k^2", "var": "k", "lower": "1", "upper": "#1"}),
    );
    assert!(Server::text(&res).contains("55"), "{res}");
    s.call(
        4,
        "prod",
        json!({"expr": "k", "var": "k", "lower": "1", "upper": "#1"}),
    );
    let (_, record) = s.finish();
    assert_eq!(
        record[0]["op"]["Simplify"]["expr"],
        json!("sum(k^2, k, 1, 5)"),
        "{record}"
    );
    assert_eq!(
        record[1]["op"]["Simplify"]["expr"],
        json!("prod(k, k, 1, 5)"),
        "{record}"
    );
}

#[test]
fn sum_without_a_bound_is_a_params_error_and_runs_no_job() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "sum", json!({"expr": "k^2", "var": "k", "lower": "1"}));
    assert_eq!(res["error"]["code"], json!(-32602), "{res}");
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

#[test]
fn a_reserved_variable_is_a_tool_error_before_any_job_and_adds_nothing() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let i = "the imaginary unit";
    let e = "Euler's number";
    let calls = [
        (
            "sum",
            json!({"expr": "i^2", "var": "i", "lower": "1", "upper": "4"}),
            i,
        ),
        (
            "prod",
            json!({"expr": "i", "var": "i", "lower": "1", "upper": "4"}),
            i,
        ),
        ("derivative", json!({"expr": "x*e", "var": "e"}), e),
        (
            "integrate",
            json!({"expr": "x", "var": "pi"}),
            "the number pi",
        ),
        ("limit", json!({"expr": "i", "var": "i", "at": "0"}), i),
        (
            "taylor",
            json!({"expr": "x", "var": "e", "at": "0", "degree": 3}),
            e,
        ),
    ];
    for (id, (tool, arguments, meaning)) in (2..).zip(calls) {
        let res = s.call(id, tool, arguments);
        assert_eq!(res["result"]["isError"], json!(true), "{tool}: {res}");
        assert!(Server::text(&res).contains(meaning), "{tool}: {res}");
    }
    let res = s.call(20, "entries", json!({}));
    assert_eq!(Server::text(&res), "", "{res}");
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

#[test]
fn limit_builds_the_limit_node_with_optional_side() {
    let mut s = Server::spawn(json!([
        {"Ok": {"results": ["1"], "note": null}},
        {"Ok": {"results": ["1"], "note": null}}
    ]));
    s.handshake();
    let res = s.call(
        2,
        "limit",
        json!({"expr": "sin x / x", "var": "x", "at": "0"}),
    );
    assert!(Server::text(&res).contains('1'), "{res}");
    s.call(
        3,
        "limit",
        json!({"expr": "sin x / x", "var": "x", "at": "0", "side": "left"}),
    );
    let (_, record) = s.finish();
    assert_eq!(
        record[0]["op"]["Simplify"]["expr"],
        json!("lim(sin(x)/x, x, 0)"),
        "{record}"
    );
    assert_eq!(
        record[1]["op"]["Simplify"]["expr"],
        json!("lim(sin(x)/x, x, 0, left)"),
        "{record}"
    );
}

#[test]
fn taylor_builds_the_taylor_node() {
    let mut s = Server::spawn(ok_script(&["1 + x"]));
    s.handshake();
    s.call(
        2,
        "taylor",
        json!({"expr": "e^x", "var": "x", "at": "0", "degree": 1}),
    );
    let (_, record) = s.finish();
    assert_simplify_of(&record, "taylor(e^x, x, 0, 1)");
}

// ---------------------------------------------------------------- plot

#[test]
fn plot_of_a_system_of_inequalities_shades_one_region() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "plot",
        json!({"exprs": ["[x + y <= 4, x >= 0, y >= 0]"], "format": "text"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let blocks = &res["result"]["content"];
    assert!(
        blocks[0]["text"].as_str().unwrap().contains("curve #1"),
        "{res}"
    );
    let svg = blocks[1]["text"].as_str().expect("an svg block");
    assert!(svg.contains("<polygon class=\"region\""), "{res}");
    assert!(!svg.contains("stroke-dasharray"), "{res}");
    let res = s.call(3, "plot", json!({"exprs": ["y > x^2"], "format": "text"}));
    let svg = res["result"]["content"][1]["text"]
        .as_str()
        .expect("an svg");
    assert!(svg.contains("stroke-dasharray"), "{res}");
    s.finish();
}

#[test]
fn plot_returns_svg_and_adds_the_curve_to_the_session() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "plot", json!({"exprs": ["x^2"], "format": "text"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let blocks = &res["result"]["content"];
    assert!(
        blocks[0]["text"].as_str().unwrap().contains("curve #1"),
        "{res}"
    );
    let svg = blocks[1]["text"].as_str().expect("an svg block");
    assert!(svg.contains("<svg"), "{res}");
    // The renderer draws each curve run as one <path class="curve" …/> element.
    assert!(svg.contains("<path class=\"curve\""), "{res}");
    // A second plot adds a second curve.
    let res = s.call(3, "plot", json!({"exprs": ["x^3"]}));
    assert!(Server::text(&res).contains("curve #2"), "{res}");
    // Each plotted expression also lands as an entry, as plotting a typed entry does.
    let res = s.call(4, "entries", json!({}));
    assert!(Server::text(&res).contains("#1"), "{res}");
    assert!(Server::text(&res).contains("x^2"), "{res}");
    assert!(Server::text(&res).contains("x^3"), "{res}");
    s.finish();
}

#[test]
fn plot_with_several_exprs_returns_one_svg_with_all_curves() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "plot",
        json!({"exprs": ["x^2", "x^3"], "format": "json"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("curves #1, #2"), "{res}");
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["curves"], json!(["#1", "#2"]), "{res}");
    assert_eq!(sc["exprs"], json!(["x^2", "x^3"]), "{res}");
    let svg = sc["svg"].as_str().expect("svg");
    assert_eq!(
        svg.matches("<path class=\"curve\"").count(),
        2,
        "one path per curve: {svg}"
    );
    assert_eq!(svg.matches("class=\"legend\"").count(), 2, "{svg}");
    // Both expressions landed as entries.
    let res = s.call(3, "entries", json!({}));
    assert!(Server::text(&res).contains("x^2"), "{res}");
    assert!(Server::text(&res).contains("x^3"), "{res}");
    s.finish();
}

#[test]
fn plot_draws_a_parametric_curve_over_t_min_and_t_max() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "plot",
        json!({"exprs": ["[cos(t), sin(t)]"], "t_min": "0", "t_max": "2pi", "format": "text"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("curve #1"), "{res}");
    let svg = res["result"]["content"][1]["text"]
        .as_str()
        .expect("an svg block");
    assert!(svg.contains("<path class=\"curve\""), "{res}");
    s.finish();
}

#[test]
fn plot_with_points_draws_dots() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "plot",
        json!({"exprs": ["[cos(x deg), sin(x deg)]"], "t_min": "0", "t_max": "360", "points": 13, "format": "text"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let svg = res["result"]["content"][1]["text"]
        .as_str()
        .expect("an svg block");
    assert_eq!(svg.matches("class=\"dot\"").count(), 13, "{res}");
    s.finish();
}

#[test]
fn plot_of_a_family_replies_one_curve_number_per_element() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "plot",
        json!({"exprs": ["vector(x^k, k, 3)"], "format": "json"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("curves #1, #2, #3"), "{res}");
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["curves"], json!(["#1", "#2", "#3"]), "{res}");
    assert_eq!(sc["exprs"], json!(["vector(x^k, k, 3)"]), "{res}");
    s.finish();
}

#[test]
fn plot_refuses_a_bad_parameter_range() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "plot",
        json!({"exprs": ["[cos(t), sin(t)]"], "t_min": "pi", "t_max": "0"}),
    );
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    s.finish();
}

#[test]
fn plot_without_exprs_is_a_tool_error() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    for (id, args) in [(2, json!({})), (3, json!({"exprs": []}))] {
        let res = s.call(id, "plot", args);
        assert_eq!(res["result"]["isError"], json!(true), "{res}");
        assert!(!Server::text(&res).is_empty(), "{res}");
    }
    // Nothing was plotted or appended.
    let res = s.call(4, "entries", json!({}));
    assert!(!Server::text(&res).contains("#1"), "{res}");
    s.finish();
}

#[test]
fn transient_plot_adds_curves_but_no_entries() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "plot",
        json!({"exprs": ["x^2", "x^3"], "transient": true, "format": "json"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(
        Server::text(&res).contains("transient plot: x^2, x^3"),
        "{res}"
    );
    let sc = &res["result"]["structuredContent"];
    assert_eq!(sc["curves"], json!([]), "{res}");
    assert_eq!(sc["exprs"], json!(["x^2", "x^3"]), "{res}");
    let svg = sc["svg"].as_str().expect("svg");
    assert_eq!(
        svg.matches("<path class=\"curve\"").count(),
        2,
        "the svg still shows both curves: {svg}"
    );
    // No expression landed as an entry.
    let res = s.call(3, "entries", json!({}));
    assert!(!Server::text(&res).contains("#1"), "{res}");
    s.finish();
}

#[test]
fn plot_of_an_unplottable_expr_is_a_tool_error() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "plot", json!({"exprs": ["x /= 1"]}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    assert!(!Server::text(&res).is_empty(), "{res}");
    s.finish();
}

// ---------------------------------------------------------------- save/open

#[test]
fn save_and_open_round_trip_under_the_cwd() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Server::spawn_in_cwd(json!([]), dir);
    s.handshake();
    s.call(2, "append", json!({"expr": "38*42"}));
    let res = s.call(3, "save", json!({"path": "s.acas"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("s.acas"), "{res}");
    assert!(s.dir.path().join("s.acas").exists(), "the file was written");
    s.call(4, "reset", json!({}));
    let res = s.call(5, "open", json!({"path": "s.acas"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(6, "entries", json!({}));
    assert!(Server::text(&res).contains("#1"), "{res}");
    assert!(Server::text(&res).contains("38*42"), "{res}");
    s.finish();
}

#[test]
fn save_and_open_refuse_paths_outside_the_cwd_or_not_acas() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let outside_path = outside.path().join("x.acas");
    let mut s = Server::spawn_in_cwd(json!([]), dir);
    s.handshake();
    for (path, why) in [
        (
            outside_path.to_str().unwrap().to_owned(),
            "absolute, outside the CWD",
        ),
        ("../escape.acas".to_owned(), "escapes the CWD"),
        ("notes.txt".to_owned(), "not .acas"),
    ] {
        let res = s.call(2, "save", json!({"path": path}));
        assert_eq!(res["result"]["isError"], json!(true), "{why}: {res}");
        let res = s.call(3, "open", json!({"path": path}));
        assert_eq!(res["result"]["isError"], json!(true), "{why}: {res}");
    }
    // A missing file under the CWD is a tool error too, not a crash.
    let res = s.call(4, "open", json!({"path": "missing.acas"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    s.finish();
}

#[cfg(unix)]
#[test]
fn save_and_open_refuse_symlinks_that_leave_the_cwd() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    let outside = tempfile::tempdir().unwrap();
    // A directory link: `out/x.acas` is lexically under the CWD but lands outside it.
    symlink(outside.path(), cwd.join("out")).unwrap();
    // A file link to a file that is not an `.acas` file, outside the CWD.
    let target = outside.path().join("target.txt");
    std::fs::write(&target, "precious").unwrap();
    symlink(&target, cwd.join("f.acas")).unwrap();
    let mut s = Server::spawn_in_cwd(json!([]), dir);
    s.handshake();
    for path in ["out/x.acas", "f.acas"] {
        let res = s.call(2, "save", json!({"path": path}));
        assert_eq!(res["result"]["isError"], json!(true), "save {path}: {res}");
        let res = s.call(3, "open", json!({"path": path}));
        assert_eq!(res["result"]["isError"], json!(true), "open {path}: {res}");
    }
    assert!(
        !outside.path().join("x.acas").exists(),
        "nothing was written outside"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "precious");
    s.finish();
}

#[cfg(unix)]
#[test]
fn a_symlink_inside_the_cwd_still_works() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().to_owned();
    let mut s = Server::spawn_in_cwd(json!([]), dir);
    s.handshake();
    let res = s.call(2, "save", json!({"path": "real.acas"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    symlink(cwd.join("real.acas"), cwd.join("link.acas")).unwrap();
    let res = s.call(3, "open", json!({"path": "link.acas"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    s.finish();
}

#[test]
fn declare_function_vector_and_matrix_append_definitions() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "declare_function",
        json!({"name": "f", "params": ["x"], "body": "x^2"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(
        3,
        "declare_vector",
        json!({"name": "v", "values": ["1", "x"]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(
        4,
        "declare_matrix",
        json!({"name": "A", "rows": [["1", "2"], ["3", "4"]]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(
        5,
        "declare_matrix",
        json!({"name": "B", "rows": [["1"], ["1", "2"]]}),
    );
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(6, "entries", json!({}));
    let text = Server::text(&res);
    assert!(text.contains("f(x) := x^2"), "{text}");
    assert!(text.contains("v := [1, x]"), "{text}");
    assert!(text.contains("A := [[1, 2], [3, 4]]"), "{text}");
    assert!(!text.contains("B :="), "{text}");
}

// ---------------------------------------------------------------- the trig argument of simplify

#[test]
fn simplify_passes_the_trig_argument_to_the_engine_options() {
    for (arguments, expected) in [
        (json!({"expr": "sin(2x)"}), "Auto"),
        (json!({"expr": "sin(2x)", "trig": "auto"}), "Auto"),
        (json!({"expr": "sin(2x)", "trig": "expand"}), "Expand"),
        (json!({"expr": "sin(2x)", "trig": "collect"}), "Collect"),
    ] {
        let mut s = Server::spawn(ok_script(&["2*sin(x)*cos(x)"]));
        s.handshake();
        let res = s.call(2, "simplify", arguments.clone());
        assert_ne!(res["result"]["isError"], json!(true), "{res}");
        let (_, record) = s.finish();
        assert_eq!(
            record[0]["op"]["Simplify"]["options"]["trig"],
            json!(expected),
            "{arguments}: {record}"
        );
    }
}

#[test]
fn an_unknown_trig_value_is_invalid_params_naming_the_choices() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "sin(2x)", "trig": "sines"}));
    assert_eq!(res["error"]["code"], json!(-32602), "{res}");
    let message = res["error"]["message"].as_str().expect("a message");
    for choice in ["auto", "collect", "expand"] {
        assert!(message.contains(choice), "{message}");
    }
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

// ---------------------------------------------------------------- the branch and log arguments

#[test]
fn simplify_passes_the_branch_and_log_arguments_to_the_engine_options() {
    for (arguments, branch, log) in [
        (json!({"expr": "(-8)^(1/3)"}), "Principal", "Auto"),
        (
            json!({"expr": "(-8)^(1/3)", "branch": "principal"}),
            "Principal",
            "Auto",
        ),
        (
            json!({"expr": "(-8)^(1/3)", "branch": "real"}),
            "Real",
            "Auto",
        ),
        (
            json!({"expr": "(-8)^(1/3)", "branch": "any"}),
            "Any",
            "Auto",
        ),
        (
            json!({"expr": "ln(a*b)", "log": "auto"}),
            "Principal",
            "Auto",
        ),
        (
            json!({"expr": "ln(a*b)", "log": "expand"}),
            "Principal",
            "Expand",
        ),
        (
            json!({"expr": "ln(a*b)", "log": "collect"}),
            "Principal",
            "Collect",
        ),
        (
            json!({"expr": "x", "trig": "expand", "log": "expand", "branch": "real"}),
            "Real",
            "Expand",
        ),
    ] {
        let mut s = Server::spawn(ok_script(&["x"]));
        s.handshake();
        let res = s.call(2, "simplify", arguments.clone());
        assert_ne!(res["result"]["isError"], json!(true), "{res}");
        let (_, record) = s.finish();
        let options = &record[0]["op"]["Simplify"]["options"];
        assert_eq!(options["branch"], json!(branch), "{arguments}: {record}");
        assert_eq!(options["log"], json!(log), "{arguments}: {record}");
    }
}

#[test]
fn the_calculus_tools_pass_the_branch_argument_to_the_engine_options() {
    let calls = [
        ("derivative", json!({"expr": "x^3", "var": "x"})),
        ("integrate", json!({"expr": "2x", "var": "x"})),
        (
            "integrate",
            json!({"expr": "2x", "var": "x", "lower": "0", "upper": "1"}),
        ),
        (
            "sum",
            json!({"expr": "k", "var": "k", "lower": "1", "upper": "3"}),
        ),
        (
            "prod",
            json!({"expr": "k", "var": "k", "lower": "1", "upper": "3"}),
        ),
        ("limit", json!({"expr": "sin(x)/x", "var": "x", "at": "0"})),
        (
            "taylor",
            json!({"expr": "sin(x)", "var": "x", "at": "0", "degree": 3}),
        ),
    ];
    for (tool, arguments) in calls {
        for (branch, expected) in [
            (None, "Principal"),
            (Some("real"), "Real"),
            (Some("any"), "Any"),
        ] {
            let mut arguments = arguments.clone();
            if let Some(branch) = branch {
                arguments["branch"] = json!(branch);
            }
            let mut s = Server::spawn(ok_script(&["0"]));
            s.handshake();
            let res = s.call(2, tool, arguments.clone());
            assert_ne!(res["result"]["isError"], json!(true), "{tool} {res}");
            let (_, record) = s.finish();
            let options = &record[0]["op"]["Simplify"]["options"];
            assert_eq!(
                options["branch"],
                json!(expected),
                "{tool} {arguments}: {record}"
            );
            assert_eq!(options["trig"], json!("Auto"), "{tool}: {record}");
            assert_eq!(options["log"], json!("Auto"), "{tool}: {record}");
        }
    }
}

#[test]
fn an_unknown_branch_or_log_value_is_invalid_params_naming_the_choices() {
    for (tool, arguments, key, choices) in [
        (
            "simplify",
            json!({"expr": "x", "branch": "sideways"}),
            "branch",
            ["principal", "real", "any"],
        ),
        (
            "simplify",
            json!({"expr": "x", "log": "sideways"}),
            "log",
            ["auto", "expand", "collect"],
        ),
        (
            "integrate",
            json!({"expr": "x", "var": "x", "branch": "sideways"}),
            "branch",
            ["principal", "real", "any"],
        ),
        (
            "derivative",
            json!({"expr": "x", "var": "x", "branch": "sideways"}),
            "branch",
            ["principal", "real", "any"],
        ),
    ] {
        let mut s = Server::spawn(json!([]));
        s.handshake();
        let res = s.call(2, tool, arguments.clone());
        assert_eq!(res["error"]["code"], json!(-32602), "{tool} {key}: {res}");
        let message = res["error"]["message"].as_str().expect("a message");
        for choice in choices {
            assert!(message.contains(choice), "{tool} {key}: {message}");
        }
        let (_, record) = s.finish();
        assert_eq!(record, json!([]), "no engine request was made");
    }
}

#[test]
fn only_the_simplify_and_calculus_tools_list_the_branch_argument() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tool list");
    for tool in tools {
        let name = tool["name"].as_str().expect("a name");
        let has_branch = tool["inputSchema"]["properties"]
            .as_object()
            .is_some_and(|properties| properties.contains_key("branch"));
        let expected = matches!(
            name,
            "simplify" | "derivative" | "integrate" | "limit" | "sum" | "prod" | "taylor"
        );
        assert_eq!(has_branch, expected, "{name}");
        let has_log = tool["inputSchema"]["properties"]
            .as_object()
            .is_some_and(|properties| properties.contains_key("log"));
        assert_eq!(has_log, name == "simplify", "{name}");
    }
    s.finish();
}

#[test]
fn an_integer_is_an_expression_wherever_input_syntax_is_expected() {
    let mut s = Server::spawn(json!([
        {"Ok": {"results": ["1"], "note": null}},
        {"Ok": {"results": ["4"], "note": null}},
        {"Ok": {"results": ["-3"], "note": null}}
    ]));
    s.handshake();
    let res = s.call(
        2,
        "integrate",
        json!({"expr": "2x", "var": "x", "lower": 0, "upper": 1}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(3, "simplify", json!({"expr": 4}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(
        4,
        "limit",
        json!({"expr": "x^2", "var": "x", "at": -2, "side": "left"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let (_, record) = s.finish();
    assert_eq!(
        record[0]["op"]["Simplify"]["expr"],
        json!("int(2*x, x, 0, 1)"),
        "{record}"
    );
    assert_eq!(record[1]["op"]["Simplify"]["expr"], json!("4"), "{record}");
    let limit = record[2]["op"]["Simplify"]["expr"].as_str().expect("text");
    assert!(limit.contains("-2"), "{record}");
}

#[test]
fn a_float_and_a_negative_number_are_accepted_as_plot_parameter_bounds() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    for (id, bounds) in [
        (2, json!({"t_min": 0, "t_max": 4})),
        (3, json!({"t_min": -1.5, "t_max": 6.5})),
    ] {
        let mut arguments = json!({"exprs": ["[cos(t), sin(t)]"]});
        for (key, value) in bounds.as_object().expect("an object") {
            arguments[key] = value.clone();
        }
        let res = s.call(id, "plot", arguments);
        assert_ne!(res["result"]["isError"], json!(true), "{res}");
        assert!(Server::text(&res).contains("curve"), "{res}");
    }
    s.finish();
}

#[test]
fn numbers_are_accepted_inside_lists_pairs_and_rows() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "plot", json!({"exprs": [2, "x"]}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("curves"), "{res}");
    let res = s.call(
        3,
        "substitute",
        json!({"expr": "x + y", "pairs": [["x", 3], ["y", 4]]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert!(Server::text(&res).contains("3 + 4"), "{res}");
    let res = s.call(
        4,
        "declare_vector",
        json!({"name": "v", "values": [1, 2, "x"]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = s.call(
        5,
        "declare_matrix",
        json!({"name": "m", "rows": [[1, 2], [3, 4]]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    s.finish();
}

#[test]
fn a_boolean_or_null_where_an_expression_goes_is_refused_with_a_clear_message() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    for (id, arguments) in [
        (2, json!({"expr": true})),
        (3, json!({"expr": null})),
        (4, json!({"expr": ["x"]})),
    ] {
        let res = s.call(id, "simplify", arguments.clone());
        assert_eq!(res["error"]["code"], json!(-32602), "{arguments}: {res}");
        let message = res["error"]["message"].as_str().expect("a message");
        assert!(
            message.contains("an expression as a string or a number"),
            "{arguments}: {message}"
        );
    }
    let (_, record) = s.finish();
    assert_eq!(record, json!([]), "no engine request was made");
}

#[test]
fn the_schema_of_an_expression_is_a_string_or_a_number_and_a_name_stays_a_string() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let list = s.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("a tools array");
    let schema_of = |tool: &str, property: &str| -> String {
        tools
            .iter()
            .find(|t| t["name"] == json!(tool))
            .unwrap_or_else(|| panic!("no tool {tool}"))["inputSchema"]["properties"][property]
            .to_string()
    };
    for (tool, property) in [
        ("simplify", "expr"),
        ("integrate", "lower"),
        ("limit", "at"),
        ("plot", "t_min"),
        ("define", "rhs"),
    ] {
        let schema = schema_of(tool, property);
        assert!(
            schema.contains("string") && schema.contains("number"),
            "{tool}.{property}: {schema}"
        );
    }
    for (tool, property) in [
        ("integrate", "var"),
        ("declare", "name"),
        ("declare", "interval"),
    ] {
        let schema = schema_of(tool, property);
        assert!(
            schema.contains("string") && !schema.contains("number"),
            "{tool}.{property}: {schema}"
        );
    }
    s.finish();
}

#[test]
fn plot_replies_the_curves_line_alone_by_default() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "plot", json!({"exprs": ["x^2", "x^3"]}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let content = res["result"]["content"].as_array().expect("blocks");
    assert_eq!(content.len(), 1, "{res}");
    assert_eq!(Server::text(&res), "curves #1, #2: x^2, x^3", "{res}");
    assert!(!res.to_string().contains("<svg"), "no picture by default");
    // The curves are still in the session, as with the picture.
    let res = s.call(3, "entries", json!({}));
    assert!(Server::text(&res).contains("x^3"), "{res}");
    s.finish();
}

#[test]
fn a_transient_compact_plot_replies_one_line() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(2, "plot", json!({"exprs": ["x^2"], "transient": true}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(Server::text(&res), "transient plot: x^2", "{res}");
    assert_eq!(
        res["result"]["content"].as_array().expect("blocks").len(),
        1,
        "{res}"
    );
    s.finish();
}

#[test]
fn a_transient_engine_call_replies_and_appends_no_entry() {
    let mut s = Server::spawn(json!([
        {"Ok": {"results": ["5*x"], "note": null}},
        {"Ok": {"results": ["2*x"], "note": null}}
    ]));
    s.handshake();
    let res = s.call(
        2,
        "simplify",
        json!({"expr": "2x+3x", "transient": true, "format": "json"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(Server::text(&res), "5*x", "{res}");
    assert_eq!(
        res["result"]["structuredContent"]["entry"],
        json!(null),
        "{res}"
    );
    let res = s.call(3, "entries", json!({}));
    assert!(!Server::text(&res).contains("#1"), "{res}");
    // The next call without `transient` lands as the first entry.
    let res = s.call(4, "simplify", json!({"expr": "x+x", "format": "json"}));
    assert_eq!(
        res["result"]["structuredContent"]["entry"],
        json!("#1"),
        "{res}"
    );
    s.finish();
}

#[test]
fn a_transient_substitute_replies_the_result_without_an_entry_line() {
    let mut s = Server::spawn(json!([]));
    s.handshake();
    let res = s.call(
        2,
        "substitute",
        json!({"expr": "x + y", "pairs": [["x", "3"], ["y", "4"]], "transient": true}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(Server::text(&res), "3 + 4", "{res}");
    let res = s.call(3, "entries", json!({}));
    assert!(!Server::text(&res).contains("#1"), "{res}");
    s.finish();
}

#[test]
fn every_engine_tool_and_substitute_advertise_transient() {
    let mut s = Server::spawn(json!([]));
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
        "sum",
        "prod",
        "substitute",
    ] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == json!(name))
            .unwrap_or_else(|| panic!("no tool {name}"));
        let property = tool["inputSchema"]["properties"]["transient"].to_string();
        assert!(property.contains("boolean"), "{name}: {tool}");
        assert!(
            !tool["inputSchema"]["required"]
                .to_string()
                .contains("transient"),
            "{name}: {tool}"
        );
    }
    s.finish();
}
