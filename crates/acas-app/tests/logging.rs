//! Logging: the binary writes `tracing` events to stderr only, honours `RUST_LOG`, and stays
//! quiet at the default level; stdout stays pure protocol in the worker and the MCP server.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

use acas_engine::{EngineOp, EngineRequest, EvalOrder, SimplifyOptions, WorkerRequest};
use acas_expr::parser::{ParseContext, parse};
use serde_json::{Value, json};

/// What a finished child left on its two streams.
struct Output {
    stdout: Vec<String>,
    stderr: String,
}

/// Starts the app binary with `args` and `rust_log` (none: the variable is removed), writes
/// `input` lines to its stdin, closes it and collects both streams.
fn run(args: &[&str], rust_log: Option<&str>, input: &[String]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_acas-app"));
    command
        .args(args)
        .env_remove("RUST_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(filter) = rust_log {
        command.env("RUST_LOG", filter);
    }
    let mut child = command.spawn().expect("the binary starts");
    let mut stdin = child.stdin.take().expect("stdin");
    for line in input {
        writeln!(stdin, "{line}").expect("write");
    }
    drop(stdin);
    let stdout = BufReader::new(child.stdout.take().expect("stdout"))
        .lines()
        .map(|line| line.expect("a line"))
        .collect();
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .expect("stderr")
        .read_to_string(&mut stderr)
        .expect("stderr is text");
    child.wait().expect("the child exits on EOF");
    Output { stdout, stderr }
}

fn simplify_job() -> String {
    let request = WorkerRequest {
        job: 1,
        request: EngineRequest {
            op: EngineOp::Simplify {
                expr: parse("1 + 1", &ParseContext::default()).expect("parses"),
                options: SimplifyOptions::default(),
            },
            env: Default::default(),
            settings: Default::default(),
            time_limit_ms: 30_000,
            order: EvalOrder::Whole,
        },
    };
    serde_json::to_string(&request).expect("json")
}

#[track_caller]
fn assert_protocol(stdout: &[String]) {
    assert!(
        !stdout.is_empty(),
        "the stream has a ready line and a reply"
    );
    for line in stdout {
        serde_json::from_str::<Value>(line).unwrap_or_else(|e| panic!("{line:?}: {e}"));
    }
}

#[test]
fn the_worker_logs_a_job_at_debug_and_keeps_stdout_protocol() {
    let out = run(
        &["--engine-worker"],
        Some("acas_engine=debug"),
        &[simplify_job()],
    );
    assert_protocol(&out.stdout);
    assert_eq!(out.stdout.len(), 2, "{:?}", out.stdout);
    assert!(out.stderr.contains("job done"), "{}", out.stderr);
}

#[test]
fn the_worker_is_quiet_at_the_default_level() {
    let out = run(&["--engine-worker"], None, &[simplify_job()]);
    assert_protocol(&out.stdout);
    assert_eq!(out.stderr, "");
}

#[test]
fn the_mcp_server_logs_a_tool_call_at_debug_and_keeps_stdout_protocol() {
    let messages = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "logging-test", "version": "0.0.0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "simplify", "arguments": {"expr": "1+1"}}}),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_acas-app"))
        .args(["--mcp", "--headless"])
        .env("RUST_LOG", "acas_mcp=debug")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary starts");
    let mut stdin = child.stdin.take().expect("stdin");
    for message in &messages {
        writeln!(stdin, "{message}").expect("write");
    }
    // The tool's reply is the last line the test needs; the server stays up until then.
    let mut stdout = Vec::new();
    for line in BufReader::new(child.stdout.take().expect("stdout")).lines() {
        let line = line.expect("a line");
        let reply: Value = serde_json::from_str(&line).expect("every stdout line is JSON");
        let done = reply["id"] == 2;
        stdout.push(line);
        if done {
            break;
        }
    }
    drop(stdin);
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .expect("stderr")
        .read_to_string(&mut stderr)
        .expect("stderr is text");
    child.wait().expect("the server exits on EOF");
    assert_protocol(&stdout);
    assert!(stderr.contains("tool call"), "{stderr}");
}
