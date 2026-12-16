//! `piecewise(v1, c1, …)` through Simplify and Approximate: a decided condition picks its value,
//! an undecided one keeps the cases, and the values of the cases are approximated.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineResponse, SimplifyOptions};

fn run_simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

fn approximate(text: &str) -> String {
    canonical_one(run_default(EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    }))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden_lines(include_str!("fixtures/piecewise.txt")) {
        let got = canonical_one(run_simplify(&input));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn approximate_of_a_decided_piecewise_is_the_decimal_of_its_value() {
    assert_eq!(approximate("piecewise(1/3, 2 /= 1, 2)"), "0.3333333333");
}

#[test]
fn approximate_keeps_an_undecided_piecewise_and_approximates_its_values() {
    assert_eq!(
        approximate("piecewise(1/3, r /= 1, 1/7)"),
        "piecewise(0.3333333333, r /= 1, 0.1428571429)"
    );
}

#[test]
fn a_piecewise_inside_a_larger_expression_is_evaluated_in_place() {
    assert_eq!(
        canonical_one(run_simplify("2*piecewise(m, 1 = 1, f) + 1")),
        "2*m + 1"
    );
}

#[test]
fn simplify_is_stable_on_its_own_answer() {
    let first = canonical_one(run_simplify("piecewise(m, r = 1, f, r /= 1)"));
    assert_eq!(canonical_one(run_simplify(&first)), first);
}
