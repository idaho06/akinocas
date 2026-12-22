//! Calculus evaluated by Simplify: Matrix functions. Results are compared as canonical
//! text.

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

/// `(input, expected canonical text)`.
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

#[test]
fn a_matrix_of_computed_rows_has_a_determinant() {
    assert_eq!(simplify("det([[1, 0]*2, [0, 1]])"), "2");
    assert_eq!(simplify("det(transpose([[1, 0]*2, [0, 1]]))"), "2");
}

#[test]
fn a_ragged_list_has_no_determinant() {
    assert!(run("det([[1, 2], [3]])").is_err());
}

#[test]
fn a_repeated_eigenvalue_is_listed_as_often_as_its_multiplicity() {
    assert_eq!(
        simplify("eigenvalues([[0, 1, 0], [-4, 4, 0], [-2, 1, 2]])"),
        "[w = 2, w = 2, w = 2]"
    );
    assert_eq!(simplify("eigenvalues([[2, 0], [0, 2]])"), "[w = 2, w = 2]");
}

#[test]
fn charpoly_is_det_of_the_matrix_minus_the_variable() {
    for (input, expected) in [
        ("charpoly([[1, 2], [3, 4]])", "w^2 - 5*w - 2"),
        ("charpoly([[2, 0], [0, 3]], x)", "x^2 - 5*x + 6"),
        // An odd size keeps the sign of `M - w*I`.
        (
            "charpoly([[1, 0, 0], [0, 2, 0], [0, 0, 3]])",
            "-w^3 + 6*w^2 - 11*w + 6",
        ),
        ("charpoly([[w, 0], [0, 1]], x)", "x^2 - w*x - x + w"),
    ] {
        assert_eq!(
            simplify(&format!("expand({input})")),
            simplify(&format!("expand({expected})")),
            "{input}"
        );
    }
    assert_eq!(
        simplify("expand(charpoly([[a, b], [c, d]]) - (w^2 - (a + d)*w + a*d - b*c))"),
        "0"
    );
}

#[test]
fn charpoly_of_a_symbol_stays() {
    assert_eq!(simplify("charpoly(A)"), "charpoly(A)");
    assert_eq!(simplify("charpoly(A, x)"), "charpoly(A, x)");
}

#[test]
fn charpoly_needs_a_square_matrix_and_a_variable() {
    for text in [
        "charpoly([[1, 2, 3], [4, 5, 6]])",
        "charpoly([1, 2])",
        "charpoly([[1, 2], [3, 4]], 2)",
        "charpoly([[1, 2], [3, 4]], pi)",
    ] {
        assert!(
            matches!(run(text), Err(acas_engine::EngineError::Math(_))),
            "{text}: {:?}",
            run(text)
        );
    }
}

#[test]
fn a_non_square_charpoly_is_refused_by_its_own_name() {
    let got = simplify("charpoly([[1, 2, 3], [4, 5, 6]])");
    assert!(
        got.contains("charpoly: requires a square matrix, got 2×3"),
        "{got}"
    );
}

#[test]
fn charpoly_does_not_merge_its_variable_with_one_of_the_matrix() {
    for text in [
        "charpoly([[w, 0], [0, 1]])",
        "charpoly([[x, 0], [0, 1]], x)",
    ] {
        let got = simplify(text);
        assert!(got.contains("charpoly(M, x)"), "{text}: {got}");
    }
}
