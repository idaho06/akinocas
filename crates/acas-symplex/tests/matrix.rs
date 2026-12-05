//! Calculus evaluated by Simplify: Matrix arithmetic (implementation-plan P4.18a;
//! derive-reference §6). Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineResponse, SimplifyOptions};

fn run(text: &str) -> EngineResponse {
    run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    })
}

/// The canonical text of the one result, or the response's debug text.
fn simplify(text: &str) -> String {
    canonical_one(run(text))
}

/// `(input, expected canonical text)` from tests/fixtures/matrix.txt.
fn golden() -> Vec<(String, String)> {
    golden_lines(include_str!("fixtures/matrix.txt"))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden() {
        let got = simplify(&input);
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 18);
}

#[test]
fn a_shape_mismatch_is_a_math_error() {
    for text in [
        "[[1, 2], [3, 4]] + [1, 2, 3]",
        "[[1, 2], [3, 4]]*[[1, 2, 3]]",
        "[1, 2] + [1, 2, 3]",
    ] {
        assert!(
            matches!(run(text), Err(acas_engine::EngineError::Math(_))),
            "{text}: {:?}",
            run(text)
        );
    }
}

#[test]
fn a_matrix_result_simplifies_to_itself() {
    let once = simplify("[[1, 2], [3, 4]]^(-1)");
    assert_eq!(simplify(&once), once);
}
