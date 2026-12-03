//! The in-process runner (implementation-plan P2.2).

use acas_engine::{EngineError, EngineOp, EngineRequest, FakeEngine, SyncRunner};
use acas_expr::build::*;

fn simplify(expr: acas_expr::Expr, time_limit_ms: u64) -> EngineRequest {
    EngineRequest {
        op: EngineOp::Simplify(expr),
        time_limit_ms,
    }
}

#[test]
fn forwards_the_request_and_returns_the_response() {
    let fake = FakeEngine::with_responses([Ok(vec![sym("y")])]);
    let mut runner = SyncRunner::new(fake);
    let req = simplify(sym("x"), 1000);
    assert_eq!(runner.run(&req), Ok(vec![sym("y")]));
    assert_eq!(runner.engine().requests(), &[req]);
}

#[test]
fn passes_errors_through() {
    let fake = FakeEngine::with_responses([Err(EngineError::Math("1/0".into()))]);
    let mut runner = SyncRunner::new(fake);
    assert_eq!(
        runner.run(&simplify(sym("x"), 1000)),
        Err(EngineError::Math("1/0".into()))
    );
}

#[test]
fn does_not_enforce_the_time_limit() {
    // Documented limitation: only the Phase 4 process runner enforces `time_limit_ms`.
    let fake = FakeEngine::with_responses([Ok(vec![int(1)])]);
    let mut runner = SyncRunner::new(fake);
    assert_eq!(runner.run(&simplify(sym("x"), 0)), Ok(vec![int(1)]));
}

#[test]
fn gives_the_engine_back() {
    let mut runner = SyncRunner::new(FakeEngine::with_responses([Ok(vec![])]));
    runner.run(&simplify(sym("x"), 1000)).ok();
    let fake = runner.into_engine();
    assert_eq!(fake.requests().len(), 1);
}
