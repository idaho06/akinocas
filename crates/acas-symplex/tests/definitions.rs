//! The symplex engine expands the request's definitions before every operation
//! (implementation-plan P4.7; derive-reference §6). Calls are built explicitly: in the app, only
//! the session's parse context knows that `f` is a defined function (P3.4); the default context
//! reads `f(3)` as `f·3`.

mod common;
use common::*;

use acas_engine::{
    CancelToken, Engine, EngineError, EngineOp, EngineOutput, EngineResponse, Env, EnvDef,
    SimplifyOptions,
};
use acas_expr::Expr;
use acas_expr::build::*;
use acas_symplex::SymplexEngine;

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
    let mut req = request(
        EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        Default::default(),
    );
    req.env = env(defs);
    SymplexEngine::new().run(&req, &CancelToken::new())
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

// ADR 0030 §10, derive-reference checks 39–41 (implementation-plan R5a): the bound variable
// stays symbolic through definitions, and after the operation the definitions are expanded in
// the result again and it is simplified, as Derive does.

/// The canonical text of the one result: an exact fraction comes back as the engine's
/// rational, which prints as typed.
fn text(response: EngineResponse) -> String {
    match response {
        Ok(EngineOutput {
            results,
            note: None,
        }) if results.len() == 1 => acas_expr::print_canonical(&results[0]),
        other => panic!("{other:?}"),
    }
}

fn integral(children: Vec<Expr>) -> Expr {
    node(acas_expr::Head::Integral, children)
}

#[test]
fn derive_check_39_a_defined_value_inside_an_integral() {
    let defs = [(sym("x"), int(3)), (sym("a"), sym("x"))];
    assert_eq!(
        text(simplify(&defs, integral(vec![sym("a"), sym("x")]))),
        "9/2"
    );
    let f_def = (call("f", vec![sym("t")]), typed("t^2"));
    assert_eq!(
        text(simplify(
            &[f_def, (sym("x"), int(3))],
            integral(vec![call("f", vec![sym("x")]), sym("x")])
        )),
        "9"
    );
}

#[test]
fn derive_check_39_a_defined_value_inside_a_derivative() {
    let defs = [(sym("x"), int(3)), (sym("a"), sym("x"))];
    assert_eq!(
        text(simplify(
            &defs,
            node(
                acas_expr::Head::Diff,
                vec![pow(sym("a"), int(2)), sym("x"), int(1)]
            )
        )),
        "6"
    );
}

#[test]
fn derive_check_40_the_result_is_expanded_again() {
    let defs = [(sym("x"), int(3))];
    assert_eq!(
        text(simplify(&defs, integral(vec![sym("x"), sym("x")]))),
        "9/2"
    );
    let defs = [(sym("x"), int(3)), (sym("a"), sym("x"))];
    assert_eq!(
        text(simplify(
            &defs,
            integral(vec![sym("a"), sym("x"), int(0), int(1)])
        )),
        "1/2"
    );
}

#[test]
fn derive_check_41_a_free_name_in_a_body_is_captured() {
    let f_def = (call("f", vec![sym("t")]), typed("t^2 + x"));
    assert_eq!(
        text(simplify(
            &[f_def, (sym("x"), int(3))],
            integral(vec![call("f", vec![int(2)]), sym("x")])
        )),
        "33/2"
    );
}
