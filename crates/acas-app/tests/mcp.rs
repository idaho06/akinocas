//! `akinocas --mcp [--headless] [FILE.acas]`: the app binary itself serves the MCP server on
//! stdio, without opening a window.

use std::process::Command;

use acas_expr::build::*;
use acas_session::{Provenance, Session};
use serde_json::{Value, json};

mod mcp_server;
use mcp_server::Server;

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
        json!({"expr": "9^9^9", "time_limit_ms": 1500, "evaluation_order": "whole"}),
    );
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn innermost_first_returns_the_partial_result_of_a_runaway_power() {
    // The inner 9^9 reduces at once; the outer power hits the per-call limit, and the walk
    // replies with the partial tree and a note instead of an error.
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
fn sum_and_prod_tools_evaluate_through_the_real_worker() {
    let mut s = Server::spawn(&[]);
    s.handshake();
    let res = call(
        &mut s,
        2,
        "sum",
        json!({"expr": "k^2", "var": "k", "lower": "1", "upper": "5"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(res["result"]["content"][0]["text"], json!("55"), "{res}");
    let res = call(
        &mut s,
        3,
        "prod",
        json!({"expr": "k", "var": "k", "lower": "1", "upper": "5"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(res["result"]["content"][0]["text"], json!("120"), "{res}");
    // A symbolic upper bound stays in the closed form.
    let res = call(
        &mut s,
        4,
        "sum",
        json!({"expr": "k", "var": "k", "lower": "1", "upper": "n"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        res["result"]["content"][0]["text"],
        json!("n*(n + 1)/2"),
        "{res}"
    );
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn sum_resolves_a_hash_n_bound_and_maps_over_a_vector_body() {
    let mut s = Server::spawn(&[]);
    s.handshake();
    let res = call(&mut s, 2, "append", json!({"expr": "5"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    // The upper bound `#1` resolves to the appended 5.
    let res = call(
        &mut s,
        3,
        "sum",
        json!({"expr": "k^2", "var": "k", "lower": "1", "upper": "#1"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(res["result"]["content"][0]["text"], json!("55"), "{res}");
    // A vector body maps the sum element by element.
    let res = call(
        &mut s,
        4,
        "sum",
        json!({"expr": "vector(k^2, k, 1, 3)", "var": "j", "lower": "1", "upper": "2"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        res["result"]["content"][0]["text"],
        json!("[2, 8, 18]"),
        "{res}"
    );
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn sum_without_upper_is_rejected_by_schema_validation() {
    let mut s = Server::spawn(&[]);
    s.handshake();
    let res = call(
        &mut s,
        2,
        "sum",
        json!({"expr": "k^2", "var": "k", "lower": "1"}),
    );
    // A missing required argument is an invalid-params JSON-RPC error before the tool runs.
    assert_eq!(res["error"]["code"], json!(-32602), "{res}");
    let message = res["error"]["message"].as_str().expect("a message");
    assert!(message.contains("missing field `upper`"), "{message}");
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn set_setting_angle_unit_degree_makes_simplify_use_degrees() {
    let mut s = Server::spawn(&[]);
    s.handshake();
    let res = call(
        &mut s,
        2,
        "set_setting",
        json!({"name": "angle_unit", "value": "degree"}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        res["result"]["content"][0]["text"]
            .as_str()
            .expect("a text block"),
        "angle_unit = degree",
        "{res}"
    );
    let res = call(&mut s, 3, "simplify", json!({"expr": "sin(30)"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let text = res["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("1/2"), "{res}");
    let (code, _err) = s.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn solve_treats_a_vector_equality_as_a_system() {
    let mut s = Server::spawn(&[]);
    s.handshake();
    // An equality of equal-length vectors solves element by element, one result per solution.
    let res = call(
        &mut s,
        2,
        "solve",
        json!({"expr": "[x^2-1, y-2] = [0, 0]", "vars": ["x", "y"]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        res["result"]["content"][0]["text"],
        json!("[x = 1, y = 2]\n[x = -1, y = 2]"),
        "{res}"
    );
    // A named vector is substituted to a vector, so `v = [0, 0]` is the same system; the two
    // components x^2-1 = 0 and x^2-4 = 0 share no root, so there is no solution.
    let res = call(
        &mut s,
        3,
        "declare_vector",
        json!({"name": "v", "values": ["x^2-1", "x^2-4"]}),
    );
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    let res = call(&mut s, 4, "solve", json!({"expr": "v = [0, 0]"}));
    assert_ne!(res["result"]["isError"], json!(true), "{res}");
    assert_eq!(
        res["result"]["content"][0]["text"],
        json!("No solutions found"),
        "{res}"
    );
    // Sides of different lengths cannot be zipped.
    let res = call(&mut s, 5, "solve", json!({"expr": "[x, y] = [1]"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    let text = res["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(
        text.contains("vector equation sides have different lengths (2 vs 1)"),
        "{text}"
    );
    // A vector against a scalar cannot be zipped either.
    let res = call(&mut s, 6, "solve", json!({"expr": "[x, y] = 0"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    let text = res["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(
        text.contains("cannot solve a vector equation against a scalar"),
        "{text}"
    );
    // Only `=` zips: `≠` keeps the existing refusal.
    let res = call(&mut s, 7, "solve", json!({"expr": "v /= [0, 0]"}));
    assert_eq!(res["result"]["isError"], json!(true), "{res}");
    let text = res["result"]["content"][0]["text"]
        .as_str()
        .expect("a text block");
    assert!(text.contains("solving ≠ is not available yet"), "{text}");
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
