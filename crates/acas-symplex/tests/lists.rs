//! `vector` and `iterates`: evaluation by every operation that works on an expression, the
//! length cap, and the empty range.

mod common;
use common::*;

use acas_engine::{EngineError, EngineOp, EngineResponse, SimplifyOptions};
use acas_expr::{Expr, Head};

fn run_simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

/// The canonical text of the one result of `op`.
fn one(op: EngineOp) -> String {
    canonical_one(run_default(op))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden_lines(include_str!("fixtures/lists.txt")) {
        let got = canonical_one(run_simplify(&input));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn expand_evaluates_the_generator_then_expands_each_element() {
    let got = one(EngineOp::Expand {
        expr: typed("vector((a+b)^k, k, 1, 3)"),
        vars: vec![],
    });
    assert_eq!(
        got,
        "[a + b, a^2 + 2*a*b + b^2, a^3 + 3*a^2*b + 3*a*b^2 + b^3]"
    );
}

#[test]
fn approximate_evaluates_the_generator_then_approximates_each_element() {
    let got = one(EngineOp::Approximate {
        expr: typed("vector(1/k, k, 1, 3)"),
        digits: 3,
    });
    assert_eq!(got, "[1, 0.5, 0.333]");
}

#[test]
fn factor_evaluates_the_generator_then_factors_each_element() {
    let got = one(EngineOp::Factor {
        expr: typed("vector(x^k - 1, k, 1, 3)"),
        amount: acas_engine::FactorAmount::Rational,
        vars: vec![],
    });
    assert_eq!(got, "[x - 1, (x + 1)*(x - 1), (x - 1)*(x^2 + x + 1)]");
}

#[test]
fn the_length_cap_is_a_thousand_elements() {
    let Ok(output) = run_simplify("vector(k, k, 1000)") else {
        panic!("a thousand elements are allowed");
    };
    let [Expr::Node(Head::Vector, children)] = output.results.as_slice() else {
        panic!("{output:?}");
    };
    assert_eq!(children.len(), 1000);
    for text in [
        "vector(k, k, 1001)",
        "vector(k, k, 1, 5000)",
        "vector(k, k, 0, 1, 1/1000)",
        "iterates(2*x, x, 1, 1001)",
    ] {
        let Err(error) = run_simplify(text) else {
            panic!("{text} should be refused");
        };
        assert!(
            matches!(error, EngineError::Unsupported(_)),
            "{text}: {error:?}"
        );
        assert!(error.to_string().contains("1000"), "{text}: {error}");
    }
}

#[test]
fn an_empty_range_is_an_error_not_an_empty_list() {
    for text in [
        "vector(k, k, 5, 1)",
        "vector(k, k, 1, 5, -1)",
        "vector(k, k, 0)",
    ] {
        let Err(error) = run_simplify(text) else {
            panic!("{text} has no elements");
        };
        assert!(error.to_string().contains("empty"), "{text}: {error}");
    }
}

#[test]
fn a_zero_step_is_an_error() {
    let Err(error) = run_simplify("vector(k, k, 1, 5, 0)") else {
        panic!("a zero step never ends");
    };
    assert!(error.to_string().contains("step"), "{error}");
}

#[test]
fn a_negative_step_counts_down() {
    assert_eq!(
        canonical_one(run_simplify("vector(k, k, 5, 1, -2)")),
        "[5, 3, 1]"
    );
}
