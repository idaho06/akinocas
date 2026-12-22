//! A component taken with `element(..)` is evaluated for every operation, so a component of a
//! defined point or path can be solved, checked and rewritten like any other expression.

mod common;
use common::*;

use acas_engine::{CancelToken, Engine, EngineOp, EngineResponse, Env, EnvDef, FactorAmount};
use acas_expr::build::call;
use acas_expr::{Expr, Name, print_canonical};
use acas_symplex::SymplexEngine;

/// Runs `op` with `path(t) := [10*t, t*(20 - 5*t)]` defined, and joins the results.
fn run_with_path(op: EngineOp) -> String {
    let mut req = request(op, Default::default());
    req.env = Env {
        defs: vec![EnvDef {
            target: call("path", vec![typed("t")]),
            value: typed("[10*t, t*(20 - 5*t)]"),
        }],
    };
    text(SymplexEngine::new().run(&req, &CancelToken::new()))
}

fn text(response: EngineResponse) -> String {
    match response {
        Ok(output) => output
            .results
            .iter()
            .map(print_canonical)
            .collect::<Vec<_>>()
            .join("; "),
        Err(error) => format!("{error:?}"),
    }
}

fn height(at: &str) -> Expr {
    let point = call("path", vec![typed(at)]);
    Expr::Node(
        acas_expr::Head::Fn(Name::new("element")),
        vec![point, typed("2")],
    )
}

fn relation(head: acas_expr::Head, left: Expr, right: &str) -> Expr {
    Expr::Node(head, vec![left, typed(right)])
}

#[test]
fn a_component_of_a_defined_path_solves() {
    let expr = relation(acas_expr::Head::Eq, height("t"), "0");
    let vars = vec![Name::new("t")];
    assert_eq!(
        run_with_path(EngineOp::Solve { expr, vars }),
        "t = 0; t = 4"
    );
}

#[test]
fn a_component_of_a_defined_path_solves_generally() {
    let op = EngineOp::SolveGeneral {
        expr: relation(acas_expr::Head::Eq, height("t"), "0"),
        var: Some(Name::new("t")),
        interval: None,
    };
    assert_eq!(run_with_path(op), "t = 0; t = 4");
}

#[test]
fn a_component_of_a_defined_path_is_checked() {
    let expr = relation(acas_expr::Head::Gt, height("1"), "14");
    assert_eq!(run_with_path(EngineOp::Check(expr)), "true");
}

#[test]
fn a_component_of_a_defined_path_expands_and_factors() {
    let op = EngineOp::Expand {
        expr: height("t"),
        vars: Vec::new(),
    };
    assert_eq!(run_with_path(op), "20*t - 5*t^2");
    let op = EngineOp::Factor {
        expr: height("t"),
        amount: FactorAmount::Rational,
        vars: Vec::new(),
    };
    assert_eq!(run_with_path(op), "-(5*t*(t - 4))");
}

#[test]
fn the_vector_inside_a_component_is_evaluated_first() {
    let expr = typed("element([[1, 0], [0, 2]]*[x, x], 2) = 4");
    let vars = Vec::new();
    assert_eq!(text(run_default(EngineOp::Solve { expr, vars })), "x = 2");
}
