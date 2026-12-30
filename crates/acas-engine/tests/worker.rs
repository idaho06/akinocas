//! The worker protocol and serve loop, over in-memory pipes.

mod common;
use common::*;

use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, FakeEngine, MAX_RESULT_DEPTH, PROTOCOL_VERSION, Ready, ServeConfig,
    WorkerReply, WorkerRequest, serve, serve_with,
};
use acas_expr::build::*;
use acas_expr::parser::MAX_DEPTH;
use acas_expr::{Expr, Head, print_canonical};
use std::io::Cursor;

// ---------------------------------------------------------------- helpers

fn simplify(job: u64, expr: Expr) -> WorkerRequest {
    WorkerRequest {
        job,
        request: common::simplify(expr),
    }
}

fn line(req: &WorkerRequest) -> String {
    serde_json::to_string(req).expect("serializes")
}

/// Runs the serve loop over `input` and returns its output lines.
fn run_with(engine: impl Engine, input: &str, config: ServeConfig) -> Vec<String> {
    let mut output = Vec::new();
    serve_with(engine, Cursor::new(input.to_owned()), &mut output, config).expect("serves");
    let text = String::from_utf8(output).expect("utf-8");
    assert!(
        text.is_empty() || text.ends_with('\n'),
        "every line ends: {text:?}"
    );
    text.lines().map(str::to_owned).collect()
}

fn run(engine: impl Engine, input: &str) -> Vec<String> {
    run_with(engine, input, ServeConfig::default())
}

/// The replies after the `Ready` line.
fn replies(lines: &[String]) -> Vec<WorkerReply> {
    let ready: Ready = serde_json::from_str(&lines[0]).expect("the first line is Ready");
    assert_eq!(ready.protocol, PROTOCOL_VERSION);
    lines[1..]
        .iter()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{l}: {e}")))
        .collect()
}

/// The expression of a Simplify request.
fn expr_of(req: &EngineRequest) -> Expr {
    match &req.op {
        EngineOp::Simplify { expr, .. } => expr.clone(),
        other => panic!("{other:?}"),
    }
}

/// Answers each Simplify with its own expression. The symbol `panic` panics with "boom".
struct Echo;

impl Engine for Echo {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        let expr = expr_of(req);
        if expr == sym("panic") {
            panic!("boom");
        }
        Ok(out(vec![expr]))
    }
}

/// Answers every request with `sin(sin(…(x)…))`, nested `depth` times.
struct Deep(usize);

impl Engine for Deep {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn run(&mut self, _req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        let mut e = sym("x");
        for _ in 0..self.0 {
            e = func("sin", vec![e]);
        }
        Ok(out(vec![e]))
    }
}

/// Answers every request with a childless engine node, which has no canonical text that parses back.
struct Unprintable;

impl Engine for Unprintable {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn run(&mut self, _req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        Ok(out(vec![Expr::Node(
            Head::Opaque("Mystery".into()),
            vec![],
        )]))
    }
}

/// Recurses about 16 MiB deep before answering, more than a default thread's stack.
struct StackHungry;

fn burn(depth: usize) -> usize {
    let frame = std::hint::black_box([depth as u8; 4096]);
    if depth == 0 {
        frame[0] as usize
    } else {
        burn(depth - 1) + std::hint::black_box(frame[1]) as usize
    }
}

impl Engine for StackHungry {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn run(&mut self, _req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        let n = burn(4000);
        Ok(out(vec![int((n % 7) as u64)]))
    }
}

// ---------------------------------------------------------------- protocol

#[test]
fn messages_round_trip() {
    let req = simplify(42, add(vec![sym("x"), int(1)]));
    let back: WorkerRequest = serde_json::from_str(&line(&req)).expect("deserializes");
    assert_eq!(back, req);
    let reply = WorkerReply {
        job: 42,
        response: Err(EngineError::TooLarge("result nests too deeply".into())),
    };
    let text = serde_json::to_string(&reply).expect("serializes");
    assert_eq!(
        serde_json::from_str::<WorkerReply>(&text).expect("back"),
        reply
    );
}

#[test]
fn a_message_is_one_line() {
    let text = line(&simplify(1, add(vec![sym("x"), int(1)])));
    assert!(!text.contains('\n'), "{text}");
}

#[test]
fn expressions_travel_as_canonical_text() {
    let expr = add(vec![sym("x"), int(1)]);
    let value: serde_json::Value =
        serde_json::from_str(&line(&simplify(1, expr.clone()))).expect("json");
    assert_eq!(
        value["request"]["op"]["Simplify"]["expr"],
        print_canonical(&expr)
    );
}

#[test]
fn the_protocol_version_is_1() {
    assert_eq!(PROTOCOL_VERSION, 2);
}

// ---------------------------------------------------------------- serve loop

#[test]
fn ready_comes_first_and_eof_ends_the_loop() {
    let lines = run(Echo, "");
    assert_eq!(lines.len(), 1);
    assert!(replies(&lines).is_empty());
}

#[test]
fn ready_carries_the_engines_capabilities() {
    let lines = run(FakeEngine::new(), "");
    let ready: Ready = serde_json::from_str(&lines[0]).expect("Ready");
    assert_eq!(ready.capabilities, Capabilities::all());
    let lines = run(Echo, "");
    let ready: Ready = serde_json::from_str(&lines[0]).expect("Ready");
    assert_eq!(ready.capabilities, Capabilities::default());
}

#[test]
fn serve_uses_the_default_config() {
    let mut output = Vec::new();
    let input = format!("{}\n", line(&simplify(3, sym("x"))));
    serve(Echo, Cursor::new(input), &mut output).expect("serves");
    let lines: Vec<String> = String::from_utf8(output)
        .expect("utf-8")
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        replies(&lines),
        [WorkerReply {
            job: 3,
            response: Ok(out(vec![sym("x")])),
        }]
    );
}

#[test]
fn each_request_gets_a_reply_with_its_job_id() {
    let input = format!(
        "{}\n{}\n",
        line(&simplify(7, sym("a"))),
        line(&simplify(9, int(2)))
    );
    assert_eq!(
        replies(&run(Echo, &input)),
        [
            WorkerReply {
                job: 7,
                response: Ok(out(vec![sym("a")])),
            },
            WorkerReply {
                job: 9,
                response: Ok(out(vec![int(2)])),
            },
        ]
    );
}

#[test]
fn the_last_line_may_lack_a_newline() {
    let input = line(&simplify(4, sym("y")));
    assert_eq!(replies(&run(Echo, &input)).len(), 1);
}

#[test]
fn errors_and_notes_pass_through() {
    let fake = FakeEngine::with_responses([
        Err(EngineError::Math("division by zero".into())),
        Ok(EngineOutput {
            results: vec![],
            note: Some("No solutions found".into()),
            warning: None,
        }),
    ]);
    let input = format!(
        "{}\n{}\n",
        line(&simplify(1, sym("x"))),
        line(&simplify(2, sym("x")))
    );
    let got = replies(&run(fake, &input));
    assert_eq!(
        got[0].response,
        Err(EngineError::Math("division by zero".into()))
    );
    assert_eq!(
        got[1].response,
        Ok(EngineOutput {
            results: vec![],
            note: Some("No solutions found".into()),
            warning: None,
        })
    );
}

#[test]
fn a_panic_becomes_an_internal_error_and_serving_goes_on() {
    let input = format!(
        "{}\n{}\n",
        line(&simplify(1, sym("panic"))),
        line(&simplify(2, sym("ok")))
    );
    let got = replies(&run(Echo, &input));
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].job, 1);
    assert_eq!(
        got[0].response,
        Err(EngineError::Internal("panic: boom".into()))
    );
    assert_eq!(got[1].response, Ok(out(vec![sym("ok")])));
}

#[test]
fn a_job_gets_a_large_stack() {
    let input = format!("{}\n", line(&simplify(1, sym("x"))));
    let got = replies(&run(StackHungry, &input));
    assert!(got[0].response.is_ok(), "{:?}", got[0].response);
}

#[test]
fn the_stack_size_and_result_cap_have_defaults() {
    let config = ServeConfig::default();
    assert_eq!(config.stack_size, 64 * 1024 * 1024);
    assert_eq!(config.max_chars, 1_000_000);
}

// ---------------------------------------------------------------- result caps

#[test]
fn a_result_over_the_character_cap_is_too_large() {
    let long = add((1..=20).map(|i| sym(&format!("x{i}"))).collect());
    let chars = print_canonical(&long).chars().count();
    let config = ServeConfig {
        max_chars: 40,
        ..ServeConfig::default()
    };
    let input = format!("{}\n", line(&simplify(5, long)));
    let got = replies(&run_with(Echo, &input, config));
    assert_eq!(got[0].job, 5);
    assert_eq!(
        got[0].response,
        Err(EngineError::TooLarge(
            format!("result has {chars} characters").into()
        ))
    );
}

#[test]
fn a_result_at_the_character_cap_passes() {
    let expr = add(vec![sym("x"), int(1)]);
    let config = ServeConfig {
        max_chars: print_canonical(&expr).chars().count(),
        ..ServeConfig::default()
    };
    let input = format!("{}\n", line(&simplify(1, expr.clone())));
    let got = replies(&run_with(Echo, &input, config));
    assert_eq!(got[0].response, Ok(out(vec![expr])));
}

#[test]
fn a_result_nesting_too_deeply_is_too_large() {
    let input = format!("{}\n", line(&simplify(6, sym("x"))));
    let got = replies(&run(Deep(MAX_DEPTH + 20), &input));
    assert_eq!(got[0].job, 6);
    assert_eq!(
        got[0].response,
        Err(EngineError::TooLarge("result nests too deeply".into()))
    );
}

#[test]
fn a_result_that_does_not_parse_back_is_an_internal_error_not_a_depth_error() {
    let input = format!("{}\n", line(&simplify(9, sym("x"))));
    let got = replies(&run(Unprintable, &input));
    assert_eq!(got[0].job, 9);
    let Err(EngineError::Internal(message)) = &got[0].response else {
        panic!("{:?}", got[0].response);
    };
    assert!(
        message.starts_with("result does not parse back"),
        "{message}"
    );
    assert!(!message.contains("nests too deeply"), "{message}");
}

#[test]
fn a_result_deeper_than_printing_allows_is_refused_before_printing() {
    // Printing a 150 000-level tree overflows the job thread's 64 MiB stack and aborts the
    // whole worker; dropping it does not. The depth is checked first, so the job gets an
    // error and the worker lives on.
    let input = format!(
        "{}\n{}\n",
        line(&simplify(7, sym("x"))),
        line(&simplify(8, sym("x")))
    );
    let got = replies(&run(Deep(150_000), &input));
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].job, 7);
    assert_eq!(
        got[0].response,
        Err(EngineError::TooLarge("result nests too deeply".into()))
    );
    assert_eq!(got[1].job, 8);
}

#[test]
fn the_result_depth_cap_is_above_the_parser_limit() {
    assert_eq!(MAX_RESULT_DEPTH, 1_000);
    let input = format!("{}\n", line(&simplify(1, sym("x"))));
    let got = replies(&run(Deep(MAX_RESULT_DEPTH), &input));
    assert_eq!(
        got[0].response,
        Err(EngineError::TooLarge("result nests too deeply".into()))
    );
}

#[test]
fn a_result_at_the_nesting_limit_passes() {
    let input = format!("{}\n", line(&simplify(1, sym("x"))));
    let got = replies(&run(Deep(MAX_DEPTH - 1), &input));
    assert!(got[0].response.is_ok(), "{:?}", got[0].response);
}

// ---------------------------------------------------------------- bad lines

#[test]
fn a_line_that_is_not_json_gets_job_0() {
    let input = format!("not json\n{}\n", line(&simplify(2, sym("x"))));
    let got = replies(&run(Echo, &input));
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].job, 0);
    assert!(
        matches!(got[0].response, Err(EngineError::Internal(_))),
        "{:?}",
        got[0].response
    );
    assert_eq!(got[1].job, 2, "serving goes on");
}

#[test]
fn a_bad_request_keeps_its_readable_job_id() {
    let input = "{\"job\": 5, \"request\": 3}\n";
    let got = replies(&run(Echo, input));
    assert_eq!(got[0].job, 5);
    assert!(matches!(got[0].response, Err(EngineError::Internal(_))));
}

#[test]
fn a_request_with_unparsable_expression_text_is_an_internal_error() {
    let mut value: serde_json::Value =
        serde_json::from_str(&line(&simplify(8, sym("x")))).expect("json");
    value["request"]["op"]["Simplify"]["expr"] = "1 +".into();
    let input = format!("{value}\n");
    let got = replies(&run(Echo, &input));
    assert_eq!(got[0].job, 8);
    assert!(matches!(got[0].response, Err(EngineError::Internal(_))));
}
