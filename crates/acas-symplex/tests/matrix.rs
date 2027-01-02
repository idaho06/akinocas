//! Calculus evaluated by Simplify: Matrix arithmetic. Results are compared as canonical
//! text.

mod common;
use common::*;

use acas_engine::{
    AngleUnit, EngineError, EngineOp, EngineResponse, EvalSettings, FactorAmount, SimplifyOptions,
};
use acas_expr::build::{int, sym};
use acas_expr::{parse_canonical, print_canonical, substitute};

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

/// A matrix-valued `piecewise` whose first condition holds.
const DECIDED: &str = "piecewise([[1, 2], [3, 4]], 1 = 1)";

/// A vector-valued `piecewise` with a condition no operation can decide, in a dot product.
const UNDECIDED: &str = "piecewise([1, 2], x > 0, [3, 4]) . [1, 1]";

fn expand_of(text: &str) -> EngineResponse {
    run_default(EngineOp::Expand {
        expr: typed(text),
        vars: Vec::new(),
    })
}

fn factor_of(text: &str) -> EngineResponse {
    run_default(EngineOp::Factor {
        expr: typed(text),
        amount: FactorAmount::Rational,
        vars: Vec::new(),
    })
}

/// The verdict of a Check as canonical text, with its note when it has one.
fn check_of(text: &str) -> (String, Option<String>) {
    let output = run_default(EngineOp::Check(typed(text))).expect(text);
    (
        print_canonical(&output.results[0]),
        output.note.map(String::from),
    )
}

fn solve_of(text: &str) -> EngineResponse {
    run_default(EngineOp::Solve {
        expr: typed(text),
        vars: Vec::new(),
    })
}

#[test]
fn every_operation_takes_the_value_of_a_decided_matrix_piecewise() {
    let product = format!("{DECIDED} . [1, 1]");
    for response in [run(&product), expand_of(&product), factor_of(&product)] {
        assert_eq!(canonical_one(response), "[3, 7]");
    }
    let (verdict, note) = check_of(&format!("{product} = [3, 7]"));
    assert_eq!((verdict.as_str(), note), ("true", None));
    assert_eq!(
        canonical_one(solve_of(&format!("{DECIDED} . [x, 1] = [3, 7]"))),
        "[x = 1]"
    );
}

#[test]
fn a_false_condition_selects_the_else_matrix() {
    assert_eq!(
        simplify("piecewise([[1, 2], [3, 4]], 1 = 2, [[0, 0], [0, 0]]) . [1, 1]"),
        "[0, 0]"
    );
}

#[test]
fn a_decided_vector_piecewise_takes_part_in_a_product() {
    let (verdict, note) = check_of("piecewise([1, 2], 1 = 1, [3, 4]) . [1, 1] = 3");
    assert_eq!((verdict.as_str(), note), ("true", None));
}

#[test]
fn an_undecided_list_piecewise_stays_in_its_product() {
    let expected = print_canonical(&typed(UNDECIDED));
    for response in [run(UNDECIDED), expand_of(UNDECIDED), factor_of(UNDECIDED)] {
        assert_eq!(canonical_one(response), expected);
    }
    let (_, note) = check_of(&format!("{UNDECIDED} = 3"));
    assert_eq!(note.as_deref(), Some("could not decide"));
    let (_, note) = check_of(&format!("{UNDECIDED} < 3"));
    assert!(note.is_some());
}

#[test]
fn solve_names_a_list_it_cannot_evaluate() {
    let response = solve_of("piecewise([1, 2], x > 0, [3, 4]) . [x, 1] = 3");
    match response {
        Err(EngineError::Unsupported(message)) => assert_eq!(
            message,
            "the equation holds a vector or matrix that cannot be evaluated"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn shapes_that_fit_still_evaluate() {
    assert_eq!(simplify("[1, 2] + [[1, 2]]"), "[2, 4]");
    assert_eq!(simplify("[5]^2"), "[25]");
}

#[test]
fn a_singular_inverse_stays_as_typed() {
    let stays = canonical_warned(run("[[1, 2], [2, 4]]^(-1)"), &["the matrix is singular"]);
    assert_eq!(stays, "[[1, 2], [2, 4]]^-1");
}

const MATRICES: [&str; 4] = [
    "[[2,1],[1,2]]",
    "[[1,2],[2,4]]",
    "[[1,1],[0,1]]",
    "[[0,-1],[1,0]]",
];

/// What `n :∈ Integer (0, inf)` declares.
const POSITIVE_N: [&str; 2] = ["n integer", "n > 0"];

/// The one result of Simplify on `expr` under `settings`.
fn simplified(expr: acas_expr::Expr, settings: &EvalSettings) -> acas_expr::Expr {
    let op = EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    };
    let mut output = common::run(op, settings.clone()).expect("simplifies");
    assert_eq!(output.results.len(), 1, "{:?}", output.results);
    output.results.remove(0)
}

#[test]
fn the_power_zero_of_a_square_matrix_is_the_identity() {
    for (matrix, identity) in [
        ("[[1,2],[3,4]]", "[[1, 0], [0, 1]]"),
        ("[[1,2],[2,4]]", "[[1, 0], [0, 1]]"),
        ("[[0,0],[0,0]]", "[[1, 0], [0, 1]]"),
        (
            "[[1,0,0],[0,0,0],[0,0,0]]",
            "[[1, 0, 0], [0, 1, 0], [0, 0, 1]]",
        ),
    ] {
        assert_eq!(simplify(&format!("{matrix}^0")), identity, "{matrix}");
    }
}

#[test]
fn the_power_zero_needs_a_square_matrix() {
    for text in ["[1,2]^0", "[[1,2,3],[4,5,6]]^0"] {
        let Err(EngineError::Math(message)) = run(text) else {
            panic!("{text}: {:?}", run(text));
        };
        assert!(
            message.starts_with("a power needs a square matrix, not a "),
            "{text}: {message}"
        );
    }
}

/// The formula for `matrix^n`, with `n` a positive integer, gives the plain power at
/// `n = 1, 2, 5` under `base`.
fn assert_formula_matches_powers(base: &EvalSettings) {
    let settings = declared(base.clone(), &POSITIVE_N);
    for matrix in MATRICES {
        let formula = simplified(typed(&format!("{matrix}^n")), &settings);
        let printed = print_canonical(&formula);
        assert!(!printed.contains("]]^n"), "{matrix}: {printed}");
        for k in [1, 2, 5] {
            let at_k = substitute(&formula, &[(sym("n"), int(k))]);
            assert_eq!(
                print_canonical(&simplified(at_k, base)),
                print_canonical(&simplified(typed(&format!("{matrix}^{k}")), base)),
                "{matrix}^{k} from {printed}"
            );
        }
    }
}

#[test]
fn the_symbolic_power_gives_the_plain_powers() {
    assert_formula_matches_powers(&EvalSettings::default());
}

#[test]
fn the_symbolic_power_gives_the_plain_powers_in_degree_mode() {
    assert_formula_matches_powers(&EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    });
}

#[test]
fn a_symbolic_power_without_a_formula_stays_as_typed() {
    let settings = declared(EvalSettings::default(), &POSITIVE_N);
    for (text, printed) in [
        ("[[0,1],[0,0]]^n", "[[0, 1], [0, 0]]^n"),
        ("[[0,0],[0,0]]^n", "[[0, 0], [0, 0]]^n"),
    ] {
        assert_eq!(
            print_canonical(&simplified(typed(text), &settings)),
            printed
        );
    }
}
