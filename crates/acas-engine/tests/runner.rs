//! The in-process runner (implementation-plan P2.2, P4.1b).

use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, FakeEngine, SimplifyOptions, SyncRunner,
};
use acas_expr::build::*;

fn simplify(expr: acas_expr::Expr, time_limit_ms: u64) -> EngineRequest {
    EngineRequest {
        op: EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms,
    }
}

fn out(results: Vec<acas_expr::Expr>) -> EngineOutput {
    EngineOutput {
        results,
        note: None,
    }
}

/// An engine that answers `Cancelled` when the token is set, and one result otherwise.
struct Watchful;

impl Engine for Watchful {
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn run(&mut self, _req: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        if cancel.is_cancelled() {
            Err(EngineError::Cancelled)
        } else {
            Ok(out(vec![int(1)]))
        }
    }
}

#[test]
fn forwards_the_request_and_returns_the_response() {
    let fake = FakeEngine::with_responses([Ok(out(vec![sym("y")]))]);
    let mut runner = SyncRunner::new(fake);
    let req = simplify(sym("x"), 1000);
    assert_eq!(
        runner.run(&req, &CancelToken::new()),
        Ok(out(vec![sym("y")]))
    );
    assert_eq!(runner.engine().requests(), &[req]);
}

#[test]
fn passes_errors_through() {
    let fake = FakeEngine::with_responses([Err(EngineError::Math("1/0".into()))]);
    let mut runner = SyncRunner::new(fake);
    assert_eq!(
        runner.run(&simplify(sym("x"), 1000), &CancelToken::new()),
        Err(EngineError::Math("1/0".into()))
    );
}

#[test]
fn passes_the_cancel_token_through() {
    let mut runner = SyncRunner::new(Watchful);
    let cancel = CancelToken::new();
    assert_eq!(
        runner.run(&simplify(sym("x"), 1000), &cancel),
        Ok(out(vec![int(1)]))
    );
    cancel.cancel();
    assert_eq!(
        runner.run(&simplify(sym("x"), 1000), &cancel),
        Err(EngineError::Cancelled)
    );
}

#[test]
fn does_not_enforce_the_time_limit() {
    // Documented limitation: only the process runner (P4.3) enforces `time_limit_ms`.
    let fake = FakeEngine::with_responses([Ok(out(vec![int(1)]))]);
    let mut runner = SyncRunner::new(fake);
    assert_eq!(
        runner.run(&simplify(sym("x"), 0), &CancelToken::new()),
        Ok(out(vec![int(1)]))
    );
}

#[test]
fn gives_the_engine_back() {
    let mut runner = SyncRunner::new(FakeEngine::with_responses([Ok(out(vec![]))]));
    runner
        .run(&simplify(sym("x"), 1000), &CancelToken::new())
        .ok();
    let fake = runner.into_engine();
    assert_eq!(fake.requests().len(), 1);
}
