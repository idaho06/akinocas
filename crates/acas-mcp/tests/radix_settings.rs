//! The output and input base over MCP, against the scripted fake engine: `set_setting` and
//! `settings` for `radix_in` and `radix_out`, the `base N:` lines an engine reply adds when the
//! output base is not 10, the `json` reply's `radix` object, and the digits an `approximate`
//! call sends so that its result has the requested digits in the output base.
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

/// `n` scripted `Ok` responses, each with these canonical results.
fn script(n: usize, results: &[&str]) -> Value {
    Value::Array(
        (0..n)
            .map(|_| json!({"Ok": {"results": results, "note": null}}))
            .collect(),
    )
}

fn set(s: &mut Server, id: i64, name: &str, value: &str) -> Value {
    s.call(id, "set_setting", json!({"name": name, "value": value}))
}

// ---- the settings ----

#[test]
fn set_setting_radix_in_and_out_reply_the_changed_line() {
    let mut s = Server::spawn(script(0, &[]));
    s.handshake();
    assert_eq!(
        Server::text(&set(&mut s, 2, "radix_out", "2")),
        "radix_out = 2"
    );
    assert_eq!(
        Server::text(&set(&mut s, 3, "radix_in", "16")),
        "radix_in = 16"
    );
    let listed = s.call(4, "settings", json!({}));
    let text = Server::text(&listed);
    assert!(text.contains("radix_in = 16\nradix_out = 2\n"), "{text}");
    assert!(text.contains("assumptions = (none)"), "{text}");
    assert!(
        text.contains("note: typed numbers are read in base 16"),
        "{text}"
    );
    s.finish();
}

#[test]
fn the_default_settings_list_base_ten_and_no_note() {
    let mut s = Server::spawn(script(0, &[]));
    s.handshake();
    let listed = s.call(2, "settings", json!({}));
    let text = Server::text(&listed);
    assert!(
        text.contains("digits = default\nradix_in = 10\nradix_out = 10\n"),
        "{text}"
    );
    assert!(!text.contains("typed"), "{text}");
    s.finish();
}

#[test]
fn set_setting_refuses_a_base_outside_two_to_thirty_six() {
    let mut s = Server::spawn(script(0, &[]));
    s.handshake();
    for (i, (name, value)) in [
        ("radix_out", "1"),
        ("radix_out", "37"),
        ("radix_in", "0"),
        ("radix_in", "ten"),
        ("radix_out", "2.5"),
        ("radix_out", ""),
    ]
    .iter()
    .enumerate()
    {
        let bad = set(&mut s, 2 + i as i64, name, value);
        assert_eq!(
            bad["result"]["isError"],
            json!(true),
            "{name} {value}: {bad}"
        );
        let text = Server::text(&bad);
        assert!(
            text.contains(name) && text.contains("2") && text.contains("36"),
            "{text}"
        );
    }
    let listed = s.call(20, "settings", json!({}));
    assert!(Server::text(&listed).contains("radix_in = 10\nradix_out = 10\n"));
    s.finish();
}

#[test]
fn the_edges_and_a_change_that_undoes() {
    let mut s = Server::spawn(script(0, &[]));
    s.handshake();
    assert_eq!(
        Server::text(&set(&mut s, 2, "radix_out", "36")),
        "radix_out = 36"
    );
    assert_eq!(
        Server::text(&set(&mut s, 3, "radix_in", "2")),
        "radix_in = 2"
    );
    s.call(4, "undo", json!({}));
    let listed = s.call(5, "settings", json!({}));
    assert!(
        Server::text(&listed).contains("radix_in = 10\nradix_out = 36\n"),
        "{listed}"
    );
    s.finish();
}

// ---- engine replies in the output base ----

#[test]
fn a_reply_in_base_ten_has_no_base_line() {
    let mut s = Server::spawn(script(1, &["32"]));
    s.handshake();
    let res = s.call(2, "simplify", json!({"expr": "2^5"}));
    assert_eq!(Server::text(&res), "32", "{res}");
    s.finish();
}

#[test]
fn a_reply_adds_the_result_in_the_output_base() {
    let mut s = Server::spawn(script(1, &["32"]));
    s.handshake();
    set(&mut s, 2, "radix_out", "2");
    let res = s.call(3, "simplify", json!({"expr": "2^5"}));
    assert_eq!(Server::text(&res), "32\nbase 2: 100000", "{res}");
    s.finish();
}

#[test]
fn every_result_gets_its_own_base_line() {
    let mut s = Server::spawn(script(1, &["x = 2", "x = 4"]));
    s.handshake();
    set(&mut s, 2, "radix_out", "2");
    let res = s.call(3, "solve", json!({"expr": "x^2 = 2x + 8"}));
    assert_eq!(
        Server::text(&res),
        "x = 2\nx = 4\nbase 2: x = 10\nbase 2: x = 100",
        "{res}"
    );
    s.finish();
}

#[test]
fn a_hexadecimal_reply_keeps_the_leading_zero() {
    let mut s = Server::spawn(script(1, &["255"]));
    s.handshake();
    set(&mut s, 2, "radix_out", "16");
    let res = s.call(3, "simplify", json!({"expr": "255"}));
    assert_eq!(Server::text(&res), "255\nbase 16: 0FF", "{res}");
    s.finish();
}

#[test]
fn the_book_factorization_in_base_two() {
    let mut s = Server::spawn(script(1, &["(x + 1)*(x - 1)*(x^2 + 1)"]));
    s.handshake();
    set(&mut s, 2, "radix_out", "2");
    let res = s.call(3, "factor", json!({"expr": "x^4 - 1"}));
    assert_eq!(
        Server::text(&res),
        "(x + 1)*(x - 1)*(x^2 + 1)\nbase 2: (x + 1)*(x - 1)*(x^10 + 1)",
        "{res}"
    );
    s.finish();
}

#[test]
fn format_text_adds_the_latex_block_in_the_base() {
    let mut s = Server::spawn(script(1, &["32"]));
    s.handshake();
    set(&mut s, 2, "radix_out", "2");
    let res = s.call(3, "simplify", json!({"expr": "2^5", "format": "text"}));
    let content = res["result"]["content"].as_array().expect("blocks");
    assert_eq!(content.len(), 2, "{res}");
    assert_eq!(Server::text(&res), "32\nbase 2: 100000", "{res}");
    assert_eq!(content[1]["text"], json!("100000"), "{res}");
    s.finish();
}

#[test]
fn format_json_carries_a_radix_object_only_off_base_ten() {
    let mut s = Server::spawn(script(2, &["32"]));
    s.handshake();
    let before = s.call(2, "simplify", json!({"expr": "2^5", "format": "json"}));
    assert!(
        before["result"]["structuredContent"]["radix"].is_null(),
        "{before}"
    );
    set(&mut s, 3, "radix_out", "2");
    let after = s.call(4, "simplify", json!({"expr": "2^5", "format": "json"}));
    let structured = &after["result"]["structuredContent"];
    assert_eq!(structured["canonical"], json!("32"), "{after}");
    assert_eq!(
        structured["radix"],
        json!({"base": 2, "text": "100000"}),
        "{after}"
    );
    assert_eq!(structured["latex"], json!("100000"), "{after}");
    s.finish();
}

// ---- approximate ----

#[test]
fn approximate_asks_the_engine_for_enough_digits_for_the_base() {
    let mut s = Server::spawn(script(3, &["1.41421"]));
    s.handshake();
    set(&mut s, 2, "radix_out", "2");
    set(&mut s, 3, "digits", "6");
    let res = s.call(4, "approximate", json!({"expr": "sqrt(2)"}));
    // Six binary digits need fewer decimal digits than six.
    assert_eq!(Server::text(&res), "1.41421\nbase 2: 1.01101", "{res}");
    set(&mut s, 5, "radix_out", "16");
    s.call(6, "approximate", json!({"expr": "sqrt(2)"}));
    s.call(7, "approximate", json!({"expr": "sqrt(2)", "digits": 8}));
    let (_, record) = s.finish();
    let digits: Vec<&Value> = record
        .as_array()
        .expect("recorded requests")
        .iter()
        .map(|r| &r["op"]["Approximate"]["digits"])
        .collect();
    // ceil(6*log10 2) + 2 = 4; ceil(6*log10 16) + 2 = 10; ceil(8*log10 16) + 2 = 12.
    assert_eq!(digits, [&json!(4), &json!(10), &json!(12)], "{record}");
}

#[test]
fn approximate_in_base_ten_asks_for_the_digits_as_before() {
    let mut s = Server::spawn(script(1, &["1.41421"]));
    s.handshake();
    s.call(2, "approximate", json!({"expr": "sqrt(2)", "digits": 6}));
    let (_, record) = s.finish();
    assert_eq!(
        record[0]["op"]["Approximate"]["digits"],
        json!(6),
        "{record}"
    );
}
