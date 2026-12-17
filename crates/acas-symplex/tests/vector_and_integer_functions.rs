//! Simplify of `trace`, `dimension`, `element`, `identity_matrix`, `cross` and `perm`. Results
//! are compared as canonical text; inputs are canonical text too.

mod common;
use common::*;

use acas_engine::{EngineError, EngineOp, EngineResponse, SimplifyOptions};
use acas_expr::parse_canonical;

fn run(text: &str) -> EngineResponse {
    let expr = parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    run_default(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    })
}

fn simplify(text: &str) -> String {
    canonical_one(run(text))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in [
        // trace: the sum of the diagonal
        ("trace([[1, 2], [3, 4]])", "5"),
        ("trace([[a, b], [c, d]])", "a + d"),
        ("trace([[2]])", "2"),
        ("trace([[1, 2, 3], [4, 5, 6], [7, 8, 9]])", "15"),
        // dimension: the length of a vector, the row count of a matrix
        ("dimension([1, 2, 3])", "3"),
        ("dimension([[1, 2], [3, 4], [5, 6]])", "3"),
        ("dimension([a])", "1"),
        // element: one index in a vector, two in a matrix
        ("element([7, 8, 9], 2)", "8"),
        ("element([7, 8, 9], 1)", "7"),
        ("element([[1, 2], [3, 4]], 2, 1)", "3"),
        ("element([[1, 2], [3, 4]], 1, 2)", "2"),
        // identity_matrix
        ("identity_matrix(1)", "[[1]]"),
        ("identity_matrix(3)", "[[1, 0, 0], [0, 1, 0], [0, 0, 1]]"),
        // cross
        ("cross([1, 2, 3], [4, 5, 6])", "[-3, 6, -3]"),
        ("cross([1, 0, 0], [0, 1, 0])", "[0, 0, 1]"),
        (
            "cross([a, b, c], [d, e, f])",
            "[b*f - c*e, c*d - a*f, a*e - b*d]",
        ),
        // perm: permutations of n things taken k at a time
        ("perm(5, 2)", "20"),
        ("perm(5, 0)", "1"),
        ("perm(5, 5)", "120"),
        ("perm(10, 3)", "720"),
        // a call that does not fit stays as typed
        ("trace(A)", "trace(A)"),
        ("dimension(x)", "dimension(x)"),
        ("element([7, 8, 9], 4)", "element([7, 8, 9], 4)"),
        ("element([7, 8, 9], k)", "element([7, 8, 9], k)"),
        ("identity_matrix(n)", "identity_matrix(n)"),
        ("perm(x, 2)", "perm(x, 2)"),
        ("perm(1/2, 2)", "perm(1/2, 2)"),
        ("cross(u, v)", "cross(u, v)"),
    ] {
        let got = simplify(input);
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_matrix_that_is_not_square_has_no_trace() {
    for text in ["trace([[1, 2, 3], [4, 5, 6]])", "trace([1, 2])"] {
        assert!(
            matches!(run(text), Err(EngineError::Math(_))),
            "{text}: {:?}",
            run(text)
        );
    }
}

#[test]
fn the_cross_product_of_vectors_that_are_not_3_vectors_is_a_math_error() {
    for text in ["cross([1, 2], [3, 4])", "cross([1, 2, 3], [4, 5])"] {
        assert!(
            matches!(run(text), Err(EngineError::Math(_))),
            "{text}: {:?}",
            run(text)
        );
    }
}

#[test]
fn a_negative_or_zero_size_has_no_identity_matrix() {
    assert_eq!(simplify("identity_matrix(0)"), "identity_matrix(0)");
    assert_eq!(simplify("identity_matrix(-2)"), "identity_matrix(-2)");
}

#[test]
fn a_huge_identity_matrix_stays_unevaluated() {
    assert_eq!(
        simplify("identity_matrix(100000)"),
        "identity_matrix(100000)"
    );
}

#[test]
fn the_result_feeds_the_other_matrix_functions() {
    assert_eq!(simplify("det(identity_matrix(3))"), "1");
    assert_eq!(simplify("trace(identity_matrix(4))"), "4");
    assert_eq!(simplify("dimension(cross([1, 2, 3], [4, 5, 6]))"), "3");
}
