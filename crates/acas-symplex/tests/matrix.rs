//! Calculus evaluated by Simplify: Matrix arithmetic. Results are compared as canonical
//! text.

mod common;
use common::*;

use acas_engine::{EngineError, EngineOp, EngineResponse, FactorAmount, SimplifyOptions};
use acas_expr::{parse_canonical, print_canonical};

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
fn a_matrix_vector_product_does_not_act_as_a_column() {
    // `M*v` is a vector, so a one-row matrix after it does not fit.
    let text = "[[1, 2], [3, 4]]*[1, 1]*[[1, 1]]";
    assert!(
        matches!(run(text), Err(EngineError::Math(_))),
        "{text}: {:?}",
        run(text)
    );
}

#[test]
fn a_matrix_result_simplifies_to_itself() {
    let once = simplify("[[1, 2], [3, 4]]^(-1)");
    assert_eq!(simplify(&once), once);
}

#[test]
fn matrix_operations_on_other_lists_give_a_result_or_a_clear_error() {
    let lists = [
        "[[1, 2], [3]]",
        "[1, [2, 3]]",
        "[[x = 1], [x = 2]]",
        "[[], [1]]",
    ];
    let operations = [
        "det(A)",
        "trace(A)",
        "row_reduce(A)",
        "eigenvalues(A)",
        "A`",
        "A^(-1)",
        "A . A",
        "A . [1, 2]",
        "[[1, 2], [3, 4]] . A",
        "element(A, 1)",
        "element(A, 1, 2)",
        "dimension(A)",
        "cross(A, A)",
        "2*A",
        "-A",
        "A + A",
        "A + [[1, 2], [3, 4]]",
        "1/A",
        "A^2",
    ];
    let mut failures = Vec::new();
    for list in lists {
        for operation in operations {
            let text = operation.replace('A', list);
            match run(&text) {
                Ok(output) => {
                    for result in &output.results {
                        let printed = print_canonical(result);
                        if parse_canonical(&printed).is_err() {
                            failures.push(format!("{text}: {printed} does not read back"));
                        }
                    }
                }
                Err(EngineError::Math(_) | EngineError::Unsupported(_)) => {}
                Err(err) => failures.push(format!("{text}: {err:?}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_matrix_operation_on_another_list_says_it_is_not_a_matrix() {
    let lists = [
        "[[1, 2], [3]]",
        "[1, [2, 3]]",
        "[[x = 1], [x = 2]]",
        "[[[1, 2], 0], [0, 1]]",
    ];
    let operations = [
        "det(A)",
        "trace(A)",
        "row_reduce(A)",
        "eigenvalues(A)",
        "A`",
        "A^(-1)",
        "A^2",
        "A . [1, 2]",
        "[1, 2] . A",
        "2*A",
        "A + A",
    ];
    let message = "not a matrix: every row must be a list of the same length, holding numbers or \
                   expressions";
    let mut failures = Vec::new();
    for list in lists {
        for operation in operations {
            let text = operation.replace('A', list);
            match run(&text) {
                Err(EngineError::Math(got)) if got == message => {}
                other => failures.push(format!("{text}: {other:?}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_flat_list_transposes_to_itself() {
    assert_eq!(simplify("[1, 2, 3]`"), "[1, 2, 3]");
    assert_eq!(simplify("[x = 1, x = 2]`"), "[x = 1, x = 2]");
}

/// The canonical texts of an operation on `operand` and of Simplify on the `name` call of it.
fn command_both(
    name: &str,
    operand: &str,
    op: fn(acas_expr::Expr) -> EngineOp,
) -> (String, String) {
    (
        canonical_one(run_default(op(typed(operand)))),
        simplify(&format!("{name}({operand})")),
    )
}

#[test]
fn factor_evaluates_a_determinant_first() {
    let factor = |expr| EngineOp::Factor {
        expr,
        amount: FactorAmount::Rational,
        vars: Vec::new(),
    };
    assert_eq!(
        command_both("factor", "det([[k, 1], [1, k]])", factor),
        command_both("factor", "k^2 - 1", factor)
    );
}

#[test]
fn expand_evaluates_matrix_products_first() {
    let expand = |expr| EngineOp::Expand {
        expr,
        vars: Vec::new(),
    };
    assert_eq!(
        command_both("expand", "[x, y] . [[1, 0], [0, 1]] . [x, y]", expand),
        command_both("expand", "x^2 + y^2", expand)
    );
}

#[test]
fn a_vector_or_matrix_over_a_scalar_divides_every_entry() {
    for (input, expected) in [
        ("[2, 0]/2", "[1, 0]"),
        ("[[2, 4], [6, 8]]/2", "[[1, 2], [3, 4]]"),
        ("[a, b]/c", "[a/c, b/c]"),
        ("transpose([[2, 0]/2, [0, 1]])", "[[1, 0], [0, 1]]"),
    ] {
        assert_eq!(simplify(input), simplify(expected), "{input}");
    }
}

#[test]
fn a_vector_over_zero_stays() {
    assert_eq!(simplify("[1, 0]/0"), "[1, 0]/0");
}
