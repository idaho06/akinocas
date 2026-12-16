//! Solve of an inequality that is linear in the unknown with symbolic coefficients: a numeric
//! coefficient solves directly, a symbol of declared sign decides the direction, an undeclared
//! one gives `x*sign(k) < …/abs(k)`, and anything that is not linear in the unknown is echoed.

mod common;
use common::*;

use acas_engine::{
    Assumption, EngineError, EngineOp, EngineOutput, EngineResponse, EvalSettings, SimplifyOptions,
};
use acas_expr::{Expr, Head, Name, print_canonical};

fn settings(assumptions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    }
}

fn solve_response(assumptions: &[&str], text: &str, var: &str) -> EngineResponse {
    run(
        EngineOp::Solve {
            expr: typed(text),
            vars: vec![Name::new(var)],
        },
        settings(assumptions),
    )
}

/// The one result of Solve on `text` for `var`.
fn one(assumptions: &[&str], text: &str, var: &str) -> Expr {
    match solve_response(assumptions, text, var) {
        Ok(EngineOutput { mut results, .. }) if results.len() == 1 => results.remove(0),
        other => panic!("{text}: {other:?}"),
    }
}

fn solve(assumptions: &[&str], text: &str, var: &str) -> String {
    print_canonical(&one(assumptions, text, var))
}

/// Asserts that the answer to `text` is a relation `left <head> right` whose right side equals
/// `expected` in value: symplex spells a quotient its own way, so the difference must simplify
/// to 0.
fn assert_answer(text: &str, var: &str, head: Head, left: &str, expected: &str) {
    let answer = one(&[], text, var);
    let Expr::Node(got, parts) = &answer else {
        panic!("{text}: {answer:?}");
    };
    assert_eq!(got, &head, "{text}: {answer:?}");
    assert_eq!(print_canonical(&parts[0]), left, "{text}");
    let difference = format!("({}) - ({expected})", print_canonical(&parts[1]));
    let op = EngineOp::Simplify {
        expr: typed(&difference),
        options: SimplifyOptions::default(),
    };
    match run_default(op) {
        Ok(output) => assert_eq!(
            print_canonical(&output.results[0]),
            "0",
            "{text}: {answer:?}"
        ),
        other => panic!("{text}: {other:?}"),
    }
}

// ---- The sign of the coefficient ----

#[test]
fn an_undeclared_coefficient_gives_sign_and_abs() {
    assert_eq!(solve(&[], "k*x < 12", "x"), "x*sign(k) < 12/abs(k)");
    assert_eq!(solve(&[], "k*x >= 12", "x"), "x*sign(k) >= 12/abs(k)");
}

#[test]
fn a_positive_coefficient_keeps_the_direction() {
    assert_eq!(solve(&["k > 0"], "k*x < 12", "x"), "x < 12/k");
}

#[test]
fn a_negative_coefficient_flips_the_direction() {
    assert_eq!(solve(&["k < 0"], "k*x < 12", "x"), "x > 12/k");
    assert_eq!(solve(&["k < 0"], "k*x <= 12", "x"), "x >= 12/k");
}

#[test]
fn a_numeric_coefficient_with_a_symbolic_constant_solves_directly() {
    assert_answer("x - b < 0", "x", Head::Lt, "x", "b");
    assert_answer("2*x + b > 3", "x", Head::Gt, "x", "(3 - b)/2");
    assert_answer("-2*x + b > 3", "x", Head::Lt, "x", "(b - 3)/2");
}

// ---- A second variable ----

#[test]
fn another_variable_is_a_constant_of_the_inequality() {
    assert_answer("2*x + 3*y < 6", "x", Head::Lt, "x", "3*(2 - y)/2");
    assert_answer("2*x + 3*y < 6", "y", Head::Lt, "y", "(6 - 2*x)/3");
}

#[test]
fn a_symbolic_coefficient_and_constant_give_the_general_form() {
    let answer = solve(&[], "a*x + b > c", "x");
    assert!(answer.starts_with("x*sign(a) > "), "{answer}");
    assert!(answer.contains("abs(a)"), "{answer}");
}

// ---- What is not linear in the unknown ----

#[test]
fn a_non_linear_symbolic_inequality_is_echoed() {
    assert_eq!(solve(&[], "x^2 < a", "x"), "x^2 < a");
    assert_eq!(
        solve(&[], "a*x^2 + b*x + c > 0", "x"),
        "a*x^2 + b*x + c > 0"
    );
}

#[test]
fn without_a_named_unknown_two_names_need_a_choice() {
    assert!(matches!(
        run(
            EngineOp::Solve {
                expr: typed("k*x < 12"),
                vars: Vec::new(),
            },
            EvalSettings::default(),
        ),
        Err(EngineError::Unsupported(message)) if message == "choose a variable"
    ));
}
