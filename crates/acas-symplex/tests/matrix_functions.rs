//! Calculus evaluated by Simplify: Matrix functions (implementation-plan P4.18b-2;
//! derive-reference §2b checks 3 and 12). Results are compared as canonical text.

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

/// `(input, expected canonical text)` from tests/fixtures/matrix_functions.txt.
fn golden() -> Vec<(String, String)> {
    golden_lines(include_str!("fixtures/matrix_functions.txt"))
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
    assert!(golden().len() >= 12);
}

#[test]
fn det_of_a_non_square_matrix_is_a_math_error() {
    for text in ["det([[1, 2, 3], [4, 5, 6]])", "det([1, 2])"] {
        assert!(
            matches!(run(text), Err(acas_engine::EngineError::Math(_))),
            "{text}: {:?}",
            run(text)
        );
    }
}

#[test]
fn a_function_of_a_symbol_stays() {
    // det(A) with A not a matrix is left unevaluated.
    assert_eq!(simplify("det(A)"), "det(A)");
}

#[test]
fn eigenvalues_simplifies_to_itself() {
    let once = simplify("eigenvalues([[1, 2], [3, 4]])");
    assert_eq!(simplify(&once), once);
}
