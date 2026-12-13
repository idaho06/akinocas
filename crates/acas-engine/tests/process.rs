//! The process runner over the scripted `acas-test-worker`.
//! Needs the `test-worker` feature (`just test` enables all features).

#![cfg(feature = "test-worker")]

mod common;
use common::*;

use acas_engine::{
    CancelToken, Capabilities, Capability, Engine, EngineError, EngineResponse, MAX_REQUEST_CHARS,
    OpKind, ProcessRunner, TrigMode, WorkerCommand,
};
use acas_expr::Expr;
use acas_expr::build::*;
use std::time::{Duration, Instant};

fn worker() -> WorkerCommand {
    WorkerCommand {
        program: env!("CARGO_BIN_EXE_acas-test-worker").into(),
        args: vec![],
    }
}

fn runner() -> ProcessRunner {
    ProcessRunner::new(worker()).expect("the test worker starts")
}

fn run(r: &mut ProcessRunner, expr: Expr, time_limit_ms: u64) -> EngineResponse {
    r.run(&simplify_with(expr, time_limit_ms), &CancelToken::new())
}

fn echoed(expr: Expr) -> EngineResponse {
    Ok(out(vec![expr]))
}

/// Whether process `pid` still exists (Linux only; elsewhere this check is skipped).
fn alive(pid: u32) -> bool {
    if cfg!(target_os = "linux") {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    } else {
        false
    }
}

/// Waits up to `limit` for process `pid` to be gone.
fn gone_within(pid: u32, limit: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if !alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    !alive(pid)
}

/// How far past the deadline a timeout or cancel may answer (covers kill and respawn).
const SLACK: Duration = Duration::from_millis(250);

// ---------------------------------------------------------------- the request cap

#[test]
fn a_request_line_over_the_cap_is_refused_and_the_worker_stays() {
    let mut r = runner();
    let pid = r.worker_id().expect("a worker is running");
    let huge = sym(&"a".repeat(MAX_REQUEST_CHARS + 1));
    assert!(matches!(
        run(&mut r, huge, 1000),
        Err(EngineError::TooLarge(_))
    ));
    assert_eq!(r.worker_id(), Some(pid), "the worker was not restarted");
    assert_eq!(run(&mut r, sym("x"), 1000), echoed(sym("x")));
}

// ---------------------------------------------------------------- start

#[test]
fn starts_a_worker() {
    let r = runner();
    let pid = r.worker_id().expect("a worker is running");
    assert!(alive(pid) || !cfg!(target_os = "linux"));
}

#[test]
fn a_missing_program_is_an_internal_error() {
    let cmd = WorkerCommand {
        program: "/nonexistent/acas-no-such-worker".into(),
        args: vec![],
    };
    assert!(matches!(
        ProcessRunner::new(cmd),
        Err(EngineError::Internal(_))
    ));
}

#[test]
fn a_program_that_does_not_say_ready_is_an_internal_error() {
    // This test binary, run with a filter that matches no test, prints libtest's summary (not
    // a `Ready` line) and exits.
    let not_a_worker = WorkerCommand {
        program: std::env::current_exe().expect("test binary"),
        args: vec!["--exact".into(), "no_such_test".into()],
    };
    assert!(matches!(
        ProcessRunner::new(not_a_worker),
        Err(EngineError::Internal(_))
    ));
}

#[test]
fn capabilities_come_from_the_worker() {
    let expected = Capabilities(
        [
            Capability::Op(OpKind::Simplify),
            Capability::Trig(TrigMode::Auto),
        ]
        .into_iter()
        .collect(),
    );
    assert_eq!(runner().capabilities(), expected);
}

// ---------------------------------------------------------------- requests

#[test]
fn echoes_a_request() {
    let mut r = runner();
    let e = add(vec![sym("x"), int(1)]);
    assert_eq!(run(&mut r, e.clone(), 5000), echoed(e));
}

#[test]
fn one_worker_serves_many_requests() {
    let mut r = runner();
    let pid = r.worker_id();
    for i in 0..5 {
        assert_eq!(run(&mut r, int(i), 5000), echoed(int(i)));
    }
    assert_eq!(r.worker_id(), pid, "the same warm worker");
}

#[test]
fn a_panic_in_the_worker_is_an_internal_error_and_the_worker_stays() {
    let mut r = runner();
    let pid = r.worker_id();
    let got = run(&mut r, sym("panic"), 5000);
    assert!(
        matches!(&got, Err(EngineError::Internal(m)) if m.contains("scripted panic")),
        "{got:?}"
    );
    assert_eq!(r.worker_id(), pid);
    assert_eq!(run(&mut r, sym("y"), 5000), echoed(sym("y")));
}

#[test]
fn a_huge_result_is_too_large() {
    let mut r = runner();
    assert!(matches!(
        run(&mut r, sym("huge"), 30_000),
        Err(EngineError::TooLarge(_))
    ));
    assert_eq!(run(&mut r, sym("z"), 5000), echoed(sym("z")));
}

// ---------------------------------------------------------------- time limit

#[test]
fn a_runaway_job_times_out_and_the_worker_is_replaced() {
    let mut r = runner();
    let old = r.worker_id().expect("worker");
    let start = Instant::now();
    assert_eq!(run(&mut r, sym("spin"), 300), Err(EngineError::Timeout));
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
    assert!(elapsed < Duration::from_millis(300) + SLACK, "{elapsed:?}");
    assert!(
        gone_within(old, Duration::from_secs(1)),
        "the old worker is gone"
    );
    let new = r.worker_id().expect("a new worker");
    assert_ne!(new, old);
    assert_eq!(run(&mut r, sym("x"), 5000), echoed(sym("x")));
}

// ---------------------------------------------------------------- cancel

#[test]
fn cancel_stops_a_job_and_the_worker_is_replaced() {
    let mut r = runner();
    let old = r.worker_id().expect("worker");
    let cancel = CancelToken::new();
    let setter = cancel.clone();
    let start = Instant::now();
    let timer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        setter.cancel();
    });
    let got = r.run(&simplify_with(sym("spin"), 10_000), &cancel);
    let elapsed = start.elapsed();
    timer.join().expect("timer");
    assert_eq!(got, Err(EngineError::Cancelled));
    assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
    assert!(elapsed < Duration::from_millis(300) + SLACK, "{elapsed:?}");
    assert!(
        gone_within(old, Duration::from_secs(1)),
        "the old worker is gone"
    );
    assert_ne!(r.worker_id(), Some(old));
    assert_eq!(
        r.run(&simplify_with(sym("x"), 5000), &CancelToken::new()),
        echoed(sym("x"))
    );
}

#[test]
fn an_already_cancelled_token_cancels_at_once() {
    let mut r = runner();
    let cancel = CancelToken::new();
    cancel.cancel();
    let start = Instant::now();
    assert_eq!(
        r.run(&simplify_with(sym("spin"), 10_000), &cancel),
        Err(EngineError::Cancelled)
    );
    assert!(start.elapsed() < SLACK, "{:?}", start.elapsed());
}

// ---------------------------------------------------------------- crashes

#[test]
fn a_crashed_worker_is_an_internal_error_and_is_replaced() {
    let mut r = runner();
    let old = r.worker_id().expect("worker");
    // On Windows an aborted process ends only after the OS has handled the fail-fast crash:
    // about 2 s on an idle VM, more under the parallel test load. The limit leaves room for it,
    // so the runner sees the pipe close rather than its own deadline.
    assert_eq!(
        run(&mut r, sym("abort"), 30_000),
        Err(EngineError::Internal("engine worker stopped".into()))
    );
    assert_ne!(r.worker_id(), Some(old));
    assert_eq!(run(&mut r, sym("x"), 5000), echoed(sym("x")));
}

// ---------------------------------------------------------------- drop

#[test]
fn dropping_the_runner_ends_the_worker() {
    let r = runner();
    let pid = r.worker_id().expect("worker");
    drop(r);
    assert!(gone_within(pid, Duration::from_secs(1)));
}
