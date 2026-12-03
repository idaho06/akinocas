//! The scripted fake engine (implementation-plan P2.2).

use acas_engine::{Engine, EngineError, EngineOp, EngineRequest, FakeEngine};
use acas_expr::Expr;
use acas_expr::build::*;

fn simplify(expr: Expr) -> EngineRequest {
    EngineRequest {
        op: EngineOp::Simplify(expr),
        time_limit_ms: 1000,
    }
}

#[test]
fn answers_in_script_order() {
    let mut fake = FakeEngine::with_responses([Ok(vec![sym("a")]), Err(EngineError::Timeout)]);
    assert_eq!(fake.run(&simplify(sym("x"))), Ok(vec![sym("a")]));
    assert_eq!(fake.run(&simplify(sym("y"))), Err(EngineError::Timeout));
}

#[test]
fn pushed_responses_come_after_the_script() {
    let mut fake = FakeEngine::with_responses([Ok(vec![sym("a")])]);
    fake.push_response(Ok(vec![sym("b")]));
    assert_eq!(fake.run(&simplify(sym("x"))), Ok(vec![sym("a")]));
    assert_eq!(fake.run(&simplify(sym("x"))), Ok(vec![sym("b")]));
}

#[test]
fn records_requests_in_order() {
    let mut fake = FakeEngine::with_responses([Ok(vec![]), Ok(vec![])]);
    assert!(fake.requests().is_empty());
    let first = simplify(sym("x"));
    let second = simplify(int(2));
    fake.run(&first).ok();
    fake.run(&second).ok();
    assert_eq!(fake.requests(), &[first, second]);
}

#[test]
fn empty_script_is_an_internal_error() {
    let mut fake = FakeEngine::new();
    assert!(matches!(
        fake.run(&simplify(sym("x"))),
        Err(EngineError::Internal(_))
    ));
    assert_eq!(fake.requests().len(), 1, "the request is still recorded");
}

#[test]
fn exhausted_script_is_an_internal_error() {
    let mut fake = FakeEngine::with_responses([Ok(vec![sym("a")])]);
    fake.run(&simplify(sym("x"))).ok();
    assert!(matches!(
        fake.run(&simplify(sym("x"))),
        Err(EngineError::Internal(_))
    ));
}

#[test]
fn is_an_engine_object() {
    let mut engine: Box<dyn Engine> = Box::new(FakeEngine::with_responses([Ok(vec![int(1)])]));
    assert_eq!(engine.run(&simplify(sym("x"))), Ok(vec![int(1)]));
}
