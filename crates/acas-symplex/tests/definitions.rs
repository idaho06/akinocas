//! The symplex engine expands the request's definitions before every operation
//! (implementation-plan P4.7; derive-reference §6). Calls are built explicitly: in the app, only
//! the session's parse context knows that `f` is a defined function (P3.4); the default context
//! reads `f(3)` as `f·3`.

use acas_engine::{
    CancelToken, Engine, EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse, Env,
    EnvDef, SimplifyOptions,
};
use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn env(defs: &[(Expr, Expr)]) -> Env {
    Env {
        defs: defs
            .iter()
            .map(|(target, value)| EnvDef {
                target: target.clone(),
                value: value.clone(),
            })
            .collect(),
    }
}

fn simplify(defs: &[(Expr, Expr)], expr: Expr) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        env: env(defs),
        settings: Default::default(),
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

fn one(expr: Expr) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expr],
        note: None,
    })
}

#[test]
fn defined_variables_are_expanded_before_simplifying() {
    let defs = [(sym("a"), typed("b + 1")), (sym("b"), int(2))];
    assert_eq!(simplify(&defs, typed("a*b")), one(int(6)));
}

#[test]
fn defined_functions_are_expanded_before_simplifying() {
    let f_x = call("f", vec![sym("x")]);
    let f_def = (f_x.clone(), typed("x^2"));
    assert_eq!(
        simplify(std::slice::from_ref(&f_def), call("f", vec![int(3)])),
        one(int(9))
    );
    let g_def = (call("g", vec![sym("x")]), add(vec![f_x, int(1)]));
    assert_eq!(
        simplify(&[f_def, g_def], call("g", vec![int(2)])),
        one(int(5))
    );
}

#[test]
fn a_relation_is_expanded_on_both_sides() {
    assert_eq!(
        simplify(&[(sym("a"), int(3))], typed("a + 1 = 2*a")),
        one(eq(int(4), int(6)))
    );
}

#[test]
fn a_recursive_definition_is_a_math_error() {
    assert_eq!(
        simplify(&[(sym("a"), typed("a + 1"))], sym("a")),
        Err(EngineError::Math("recursive definition of a".into()))
    );
}

#[test]
fn a_definition_is_not_a_command_target() {
    assert!(matches!(
        simplify(&[(sym("a"), int(2))], define(sym("a"), int(1))),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn without_definitions_nothing_changes() {
    assert_eq!(
        simplify(&[], typed("x + x")),
        one(mul(vec![int(2), sym("x")]))
    );
}
