//! The engine worker entry point: `acas-app --engine-worker` serves symplex, and the app runs its
//! engine through it.

mod common;
use common::*;

use acas_app::app::AkinoApp;
use acas_app::worker;
use acas_engine::{
    CancelToken, Engine, EngineError, EngineOp, EngineOutput, EngineRequest, EvalOrder,
    ProcessRunner, SimplifyOptions, WorkerCommand, run_ordered,
};
use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_symplex::SymplexEngine;
use eframe::egui::Key;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// The built executable started as a worker.
fn worker_command() -> WorkerCommand {
    WorkerCommand {
        program: env!("CARGO_BIN_EXE_acas-app").into(),
        args: vec![worker::FLAG.into()],
    }
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|a| (*a).to_owned()).collect()
}

// ---------------------------------------------------------------- the flag

#[test]
fn the_flag_is_engine_worker() {
    assert_eq!(worker::FLAG, "--engine-worker");
}

#[test]
fn the_flag_right_after_the_program_asks_for_a_worker() {
    assert!(worker::requested(args(&["acas-app", "--engine-worker"])));
}

#[test]
fn other_arguments_start_the_app() {
    assert!(!worker::requested(args(&["acas-app"])));
    assert!(!worker::requested(args(&[])));
    assert!(!worker::requested(args(&["acas-app", "session.acas"])));
    assert!(!worker::requested(args(&[
        "acas-app",
        "x",
        "--engine-worker"
    ])));
    assert!(
        !worker::requested(args(&["--engine-worker"])),
        "that is the program name"
    );
}

#[test]
fn the_app_starts_its_own_executable_as_the_worker() {
    let cmd = worker::command().expect("current executable");
    assert_eq!(
        cmd.program,
        std::env::current_exe().expect("current executable")
    );
    assert_eq!(cmd.args, [worker::FLAG]);
}

// ---------------------------------------------------------------- the worker process

#[test]
fn the_worker_simplifies_through_the_process_runner() {
    let mut runner = ProcessRunner::new(worker_command()).expect("the worker starts");
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr: typed("(x^2 - 1)/(x - 1)"),
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 30_000,
        order: acas_engine::EvalOrder::Whole,
    };
    // The worker gives what symplex gives in this process: `x + 1` up to term order, which the
    // presentation pass settles.
    let in_process = SymplexEngine::new().run(&request, &CancelToken::new());
    let Ok(EngineOutput {
        results,
        note,
        warning: None,
    }) = &in_process
    else {
        panic!("{in_process:?}");
    };
    assert_eq!(note, &None);
    assert!(
        results == &[add(vec![sym("x"), int(1)])] || results == &[add(vec![int(1), sym("x")])],
        "{results:?}"
    );
    assert_eq!(runner.run(&request, &CancelToken::new()), in_process);
}

#[test]
fn a_runaway_integer_is_stopped_by_the_time_limit() {
    // 9^9^9 = 9^387420489 has about 370 million digits. With the caps lifted symplex
    // tries to compute it; the worker's time limit stops it, and the next request works.
    let mut runner = ProcessRunner::new(worker_command()).expect("the worker starts");
    let request = |text: &str, time_limit_ms| EngineRequest {
        op: EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms,
        order: acas_engine::EvalOrder::Whole,
    };
    let start = Instant::now();
    let got = runner.run(&request("9^9^9", 2_000), &CancelToken::new());
    let elapsed = start.elapsed();
    assert!(
        matches!(got, Err(EngineError::Timeout | EngineError::TooLarge(_))),
        "{got:?}"
    );
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
    assert!(
        runner
            .run(&request("1 + 1", 30_000), &CancelToken::new())
            .is_ok()
    );
}

#[test]
fn innermost_first_keeps_the_inner_power_when_the_outer_one_times_out() {
    // The inner 9^9 reduces to 387420489 at once; the outer power then runs into the time limit,
    // and the walk returns the tree so far with a partial-result note.
    let mut runner = ProcessRunner::new(worker_command()).expect("the worker starts");
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr: typed("9^9^9"),
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 2_000,
        order: EvalOrder::InnermostFirst,
    };
    let start = Instant::now();
    let got = run_ordered(&mut runner, &request, &CancelToken::new());
    assert!(start.elapsed() < Duration::from_secs(5));
    let output = got.expect("a partial result");
    assert_eq!(output.results, vec![pow(int(9), int(387_420_489))]);
    assert_eq!(
        output.note.as_deref(),
        Some("time limit reached; partial result")
    );
    let again = EngineRequest {
        order: EvalOrder::Whole,
        time_limit_ms: 30_000,
        op: EngineOp::Simplify {
            expr: typed("1 + 1"),
            options: SimplifyOptions::default(),
        },
        ..request
    };
    assert!(run_ordered(&mut runner, &again, &CancelToken::new()).is_ok());
}

#[test]
#[ignore = "slow: run with `just test-slow` (implementation-plan P4.21)"]
fn a_runaway_expansion_is_stopped_and_the_next_request_works() {
    // (x + y + z + w + 1)^60 expands to about 635,000 terms: the 2 s limit (or the result size
    // cap) stops it, the worker is replaced, and the next request works.
    let mut runner = ProcessRunner::new(worker_command()).expect("the worker starts");
    let request = |op, time_limit_ms| EngineRequest {
        op,
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms,
        order: acas_engine::EvalOrder::Whole,
    };
    let expand = EngineOp::Expand {
        expr: typed("(x + y + z + w + 1)^60"),
        vars: vec![],
    };
    let start = Instant::now();
    let got = runner.run(&request(expand, 2_000), &CancelToken::new());
    let elapsed = start.elapsed();
    assert!(
        matches!(got, Err(EngineError::Timeout | EngineError::TooLarge(_))),
        "{got:?}"
    );
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
    let simplify = EngineOp::Simplify {
        expr: typed("1 + 1"),
        options: SimplifyOptions::default(),
    };
    assert!(
        runner
            .run(&request(simplify, 30_000), &CancelToken::new())
            .is_ok()
    );
}

#[test]
fn the_worker_announces_the_symplex_capabilities() {
    let runner = ProcessRunner::new(worker_command()).expect("the worker starts");
    assert_eq!(runner.capabilities(), SymplexEngine::new().capabilities());
}

#[test]
fn closing_stdin_ends_the_worker() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_acas-app"))
        .arg(worker::FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawns");
    let mut first = String::new();
    BufReader::new(child.stdout.take().expect("stdout"))
        .read_line(&mut first)
        .expect("reads");
    assert!(
        first.starts_with(&format!("{{\"protocol\":{}", acas_engine::PROTOCOL_VERSION)),
        "the first line is Ready: {first}"
    );
    drop(child.stdin.take());
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("waits") {
            break status;
        }
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            panic!("the worker did not exit after stdin closed");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "{status:?}");
}

// ---------------------------------------------------------------- the app over the worker

#[test]
fn the_app_simplifies_through_the_worker() {
    let mut h = harness(AkinoApp::with_worker_command(worker_command()).expect("app"));
    author(&mut h, "x+x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].expr(), Some(&mul(vec![int(2), sym("x")])));
}

#[test]
fn the_worker_starts_with_the_first_engine_command() {
    // The window opens without waiting for a worker, so an app whose worker cannot start
    // opens quietly and says why at the first engine command.
    let cmd = WorkerCommand {
        program: "/nonexistent/acas-no-such-worker".into(),
        args: vec![],
    };
    let mut h = harness(AkinoApp::with_worker_command(cmd).expect("the app opens"));
    h.run();
    assert_eq!(h.state().status_text(), "");
    author(&mut h, "x+x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults
    let status = h.state().status_text();
    assert!(status.contains("cannot start engine worker"), "{status}");
}

#[test]
fn s_without_an_engine_shows_why_and_appends_nothing() {
    let cmd = WorkerCommand {
        program: "/nonexistent/acas-no-such-worker".into(),
        args: vec![],
    };
    let mut h = harness(AkinoApp::with_worker_command(cmd).expect("app"));
    author(&mut h, "x+x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults
    assert_eq!(h.state().session().entries().len(), 1);
    let status = h.state().status_text();
    assert!(
        status.starts_with("Simplify(#1): engine not available: "),
        "{status}"
    );
}
