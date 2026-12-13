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
