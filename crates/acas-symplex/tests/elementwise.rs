//! Calculus commands over a list: one result, a list, the elements in order.

mod common;
use common::*;

use acas_engine::{EngineError, EngineOp, EngineResponse, SimplifyOptions};

fn run_simplify(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden_lines(include_str!("fixtures/elementwise.txt")) {
        let got = canonical_one(run_simplify(&input));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_failing_element_names_the_command_and_the_element() {
    // The derivative order is above the cap for every element: the first one is named.
    let Err(error) = run_simplify("diff([x, x^2], x, 1001)") else {
        panic!("the order is above the cap");
    };
    assert!(matches!(error, EngineError::Unsupported(_)), "{error:?}");
    let text = error.to_string();
    assert!(text.contains("diff"), "{text}");
    assert!(text.contains("element 1"), "{text}");
    assert!(!text.contains("symplex tree"), "{text}");
}

#[test]
fn some_functions_of_numbers_go_element_by_element() {
    for (input, expected) in [
        ("conj([1+i, 2])", "[1 - i, 2]"),
        ("re([1+i, 2])", "[1, 2]"),
        ("im([1+i, 2])", "[1, 0]"),
        ("floor([3/2, -3/2])", "[1, -2]"),
        ("ceil([3/2, -3/2])", "[2, -1]"),
        ("mod([5, 7, 9], 3)", "[2, 1, 0]"),
        ("conj([[i, 1], [2, -i]])", "[[-i, 1], [2, i]]"),
        ("floor([[3/2, 2], [5/2, 3]])", "[[1, 2], [2, 3]]"),
        ("mod([[5, 6], [7, 8]], 3)", "[[2, 0], [1, 2]]"),
    ] {
        assert_eq!(canonical_one(run_simplify(input)), expected, "{input}");
    }
}

#[test]
fn an_element_that_is_a_list_or_a_list_divisor_keeps_the_call() {
    for input in [
        "floor([1, [2, 3]])",
        "mod(5, [2, 3])",
        "mod([5, 7], [2, 3])",
    ] {
        let output = run_simplify(input).unwrap_or_else(|error| panic!("{input}: {error:?}"));
        assert_eq!(
            acas_expr::print_canonical(&output.results[0]),
            acas_expr::print_canonical(&typed(input)),
            "{input}"
        );
    }
}
