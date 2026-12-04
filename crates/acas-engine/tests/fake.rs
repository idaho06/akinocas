//! The scripted fake engine (implementation-plan P2.2, P4.1b).

use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineOutput, EngineRequest, EnvDef,
    FakeEngine, SimplifyOptions,
};
use acas_expr::Expr;
use acas_expr::build::*;

fn simplify(expr: Expr) -> EngineRequest {
    EngineRequest {
        op: EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 1000,
    }
}

fn out(results: Vec<Expr>) -> EngineOutput {
    EngineOutput {
        results,
        note: None,
    }
}

fn run(fake: &mut FakeEngine, req: &EngineRequest) -> Result<EngineOutput, EngineError> {
    fake.run(req, &CancelToken::new())
}

#[test]
fn answers_in_script_order() {
    let mut fake = FakeEngine::with_responses([Ok(out(vec![sym("a")])), Err(EngineError::Timeout)]);
    assert_eq!(run(&mut fake, &simplify(sym("x"))), Ok(out(vec![sym("a")])));
    assert_eq!(
        run(&mut fake, &simplify(sym("y"))),
        Err(EngineError::Timeout)
    );
}

#[test]
fn pushed_responses_come_after_the_script() {
    let mut fake = FakeEngine::with_responses([Ok(out(vec![sym("a")]))]);
    fake.push_response(Ok(out(vec![sym("b")])));
    assert_eq!(run(&mut fake, &simplify(sym("x"))), Ok(out(vec![sym("a")])));
    assert_eq!(run(&mut fake, &simplify(sym("x"))), Ok(out(vec![sym("b")])));
}

#[test]
fn notes_pass_through() {
    let answer = EngineOutput {
        results: vec![],
        note: Some("No solutions found".into()),
    };
    let mut fake = FakeEngine::with_responses([Ok(answer.clone())]);
    assert_eq!(run(&mut fake, &simplify(sym("x"))), Ok(answer));
}

#[test]
fn records_requests_in_order() {
    let mut fake = FakeEngine::with_responses([Ok(out(vec![])), Ok(out(vec![]))]);
    assert!(fake.requests().is_empty());
    let first = simplify(sym("x"));
    let mut second = simplify(int(2));
    second.env.defs.push(EnvDef {
        target: sym("a"),
        value: int(1),
    });
    run(&mut fake, &first).ok();
    run(&mut fake, &second).ok();
    assert_eq!(fake.requests(), &[first, second]);
}

#[test]
fn empty_script_is_an_internal_error() {
    let mut fake = FakeEngine::new();
    assert!(matches!(
        run(&mut fake, &simplify(sym("x"))),
        Err(EngineError::Internal(_))
    ));
    assert_eq!(fake.requests().len(), 1, "the request is still recorded");
}

#[test]
fn exhausted_script_is_an_internal_error() {
    let mut fake = FakeEngine::with_responses([Ok(out(vec![sym("a")]))]);
    run(&mut fake, &simplify(sym("x"))).ok();
    assert!(matches!(
        run(&mut fake, &simplify(sym("x"))),
        Err(EngineError::Internal(_))
    ));
}

#[test]
fn a_cancelled_token_does_not_change_the_script() {
    let mut fake = FakeEngine::with_responses([Ok(out(vec![int(1)]))]);
    let cancel = CancelToken::new();
    cancel.cancel();
    assert_eq!(
        fake.run(&simplify(sym("x")), &cancel),
        Ok(out(vec![int(1)]))
    );
}

#[test]
fn reports_every_capability() {
    assert_eq!(FakeEngine::new().capabilities(), Capabilities::all());
}

#[test]
fn is_an_engine_object() {
    let mut engine: Box<dyn Engine> = Box::new(FakeEngine::with_responses([Ok(out(vec![int(1)]))]));
    assert_eq!(
        engine.run(&simplify(sym("x")), &CancelToken::new()),
        Ok(out(vec![int(1)]))
    );
    assert_eq!(engine.capabilities(), Capabilities::all());
}
