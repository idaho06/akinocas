//! Calculus evaluated by Simplify: Matrix functions. Results are compared as canonical
//! text.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineResponse, SimplifyOptions};
use acas_expr::print_canonical;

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

/// Asserts that the result of simplifying `text` is saved as text that reads back as itself.
fn assert_reads_back(text: &str) {
    let response = run(text);
    let output = response.unwrap_or_else(|error| panic!("{text}: {error:?}"));
    for result in &output.results {
        let printed = acas_expr::print_canonical(result);
        let parsed = acas_expr::parse_canonical(&printed).expect("canonical text parses");
        assert_eq!(&parsed, result, "{text}: {printed}");
    }
}

#[test]
fn rank_counts_the_independent_rows() {
    for (input, expected) in [
        ("rank([[1, 2], [3, 4]])", "2"),
        ("rank([[1, 2], [2, 4]])", "1"),
        ("rank([[1, 2, 3], [4, 5, 6], [7, 8, 9]])", "2"),
        ("rank([[1, 2, 3], [2, 4, 6]])", "1"),
        ("rank([[0, 0], [0, 0]])", "0"),
        // A vector counts as one row.
        ("rank([1, 2, 3])", "1"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
}

/// Asserts that `input` simplifies to `expected` with the warning `warning`.
fn assert_warned(input: &str, expected: &str, warning: &str) {
    let response = run_default(EngineOp::Simplify {
        expr: typed(input),
        options: SimplifyOptions::default(),
    });
    let Ok(output) = response else {
        panic!("{input}: {response:?}");
    };
    assert_eq!(print_canonical(&output.results[0]), expected, "{input}");
    assert_eq!(output.warning.as_deref(), Some(warning), "{input}");
}

#[test]
fn rank_of_a_matrix_with_parameters_is_the_general_one() {
    assert_warned(
        "rank([[k, 1], [1, 1]])",
        "2",
        "rank holds for general k; check k = 1 separately",
    );
}

#[test]
fn nullspace_lists_the_basis_vectors_as_rows() {
    for (input, expected) in [
        ("nullspace([[1, 2], [2, 4]])", "[[-2, 1]]"),
        (
            "nullspace([[1, 2, 3], [4, 5, 6], [7, 8, 9]])",
            "[[1, -2, 1]]",
        ),
        (
            "nullspace([[1, 2, 3], [2, 4, 6]])",
            "[[-2, 1, 0], [-3, 0, 1]]",
        ),
        ("nullspace([[0, 0], [0, 0]])", "[[1, 0], [0, 1]]"),
        ("nullspace([1, 1])", "[[-1, 1]]"),
        ("nullspace([[1, 0], [0, 1]])", "[]"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
        assert_reads_back(input);
    }
}

#[test]
fn nullspace_with_parameters_solves_the_system() {
    assert_warned(
        "[[a, b]] . element(nullspace([[a, b]]), 1)",
        "[0]",
        "nullspace holds for general a, b; it can differ only where a = 0",
    );
}

#[test]
fn a_nullspace_is_a_matrix_for_other_functions() {
    assert_eq!(simplify("det(nullspace([[0, 0], [0, 0]]))"), "1");
}

#[test]
fn rank_and_nullspace_of_a_symbol_stay() {
    assert_eq!(simplify("rank(A)"), "rank(A)");
    assert_eq!(simplify("nullspace(A)"), "nullspace(A)");
}

#[test]
fn rank_waits_for_the_cells_of_a_generator() {
    assert_eq!(
        simplify("vector(rank([[element([1, 0], k), 0], [0, 1]]), k, 2)"),
        "[2, 1]"
    );
}

#[test]
fn a_ragged_list_has_no_rank_and_no_nullspace() {
    assert!(run("rank([[1, 2], [3]])").is_err());
    assert!(run("nullspace([[1, 2], [3]])").is_err());
}

/// A 3×3 matrix with determinant 1.
const UNIMODULAR: &str = "[[1, 2, 3], [0, 1, 4], [5, 6, 0]]";

#[test]
fn adjugate_is_the_transposed_matrix_of_cofactors() {
    for (input, expected) in [
        ("adjugate([[1, 2], [3, 4]])", "[[4, -2], [-3, 1]]"),
        ("adjugate([[a, b], [c, d]])", "[[d, -b], [-c, a]]"),
        (
            "adjugate([[1, 2, 3], [0, 1, 4], [5, 6, 0]])",
            "[[-24, 18, 5], [20, -15, -4], [-5, 4, 1]]",
        ),
        ("adjugate([[5]])", "[[1]]"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
        assert_reads_back(input);
    }
}

#[test]
fn a_matrix_times_its_adjugate_is_the_determinant_times_the_identity() {
    let m = "[[a, b], [c, d]]";
    assert_eq!(
        simplify(&format!("expand({m} . adjugate({m}))")),
        simplify(&format!("expand(det({m}) * identity_matrix(2))"))
    );
}

#[test]
fn minor_and_cofactor_delete_one_row_and_one_column() {
    for (call, expected) in [
        ("minor(M, 1, 1)", "-24"),
        ("minor(M, 1, 2)", "-20"),
        ("minor(M, 2, 3)", "-4"),
        ("cofactor(M, 1, 1)", "-24"),
        ("cofactor(M, 1, 2)", "20"),
        ("cofactor(M, 2, 3)", "4"),
        // An index is any expression with an integer value.
        ("minor(M, 1 + 1, 2 + 1)", "-4"),
    ] {
        let input = call.replace('M', UNIMODULAR);
        assert_eq!(simplify(&input), expected, "{input}");
    }
    assert_eq!(simplify("minor([[a, b], [c, d]], 1, 2)"), "c");
    assert_eq!(simplify("cofactor([[a, b], [c, d]], 1, 2)"), "-c");
}

#[test]
fn an_index_without_a_row_or_column_leaves_the_call() {
    for name in ["minor", "cofactor"] {
        for indices in ["r, 1", "1, c", "3, 1", "1, 0", "1/2, 1"] {
            let input = format!("{name}([[1, 2], [3, 4]], {indices})");
            assert_eq!(simplify(&input), input);
        }
    }
}

#[test]
fn adjugate_minor_and_cofactor_of_a_symbol_stay() {
    for input in ["adjugate(A)", "minor(A, 1, 1)", "cofactor(A, 1, 1)"] {
        assert_eq!(simplify(input), input);
    }
}

#[test]
fn a_shape_without_the_function_is_refused_by_its_own_name() {
    for (input, message) in [
        (
            "adjugate([[1, 2, 3], [4, 5, 6]])",
            "adjugate: requires a square matrix, got 2×3",
        ),
        (
            "minor([[1, 2, 3], [4, 5, 6]], 1, 1)",
            "minor: requires a square matrix, got 2×3",
        ),
        (
            "cofactor([1, 2], 1, 1)",
            "cofactor: requires a square matrix, got a vector",
        ),
        (
            "minor([[5]], 1, 1)",
            "minor: requires at least a 2×2 matrix",
        ),
        (
            "cofactor([[5]], 1, 1)",
            "cofactor: requires at least a 2×2 matrix",
        ),
    ] {
        let got = simplify(input);
        assert!(got.contains(message), "{input}: {got}");
    }
}

#[test]
fn a_generator_builds_the_matrix_of_cofactors() {
    let cofactors = format!("vector(vector(cofactor({UNIMODULAR}, r, c), c, 3), r, 3)");
    assert_eq!(simplify(&format!("det({cofactors})")), "1");
    assert_eq!(
        simplify("det(vector(vector(minor([[1, 2], [3, 4]], r, c), c, 2), r, 2))"),
        "-2"
    );
}

#[test]
fn eigenvectors_pairs_each_eigenvalue_with_its_basis_vectors() {
    for (input, expected) in [
        (
            "eigenvectors([[2, 0], [0, 3]])",
            "[[w = 3, [0, 1]], [w = 2, [1, 0]]]",
        ),
        (
            "eigenvectors([[0, 1], [1, 0]])",
            "[[w = 1, [1, 1]], [w = -1, [-1, 1]]]",
        ),
        // A repeated eigenvalue has one pair per basis vector.
        (
            "eigenvectors([[2, 0], [0, 2]])",
            "[[w = 2, [1, 0]], [w = 2, [0, 1]]]",
        ),
        // A defective one has fewer pairs than its multiplicity.
        ("eigenvectors([[2, 1], [0, 2]])", "[[w = 2, [1, 0]]]"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
        assert_reads_back(input);
    }
}

/// The `(eigenvalue, vector)` texts of the pairs of `eigenvectors(matrix)`.
fn eigenpairs(matrix: &str) -> Vec<(String, String)> {
    use acas_expr::{Expr, Head, print_canonical};

    let text = format!("eigenvectors({matrix})");
    let output = run(&text).unwrap_or_else(|error| panic!("{text}: {error:?}"));
    let Expr::Node(Head::Vector, pairs) = &output.results[0] else {
        panic!("{text}: not a list: {:?}", output.results[0]);
    };
    pairs
        .iter()
        .map(|pair| {
            let Expr::Node(Head::Vector, items) = pair else {
                panic!("{text}: not a pair: {pair:?}");
            };
            let [Expr::Node(Head::Eq, sides), vector] = items.as_slice() else {
                panic!("{text}: not an eigenvalue and a vector: {pair:?}");
            };
            (print_canonical(&sides[1]), print_canonical(vector))
        })
        .collect()
}

#[test]
fn each_eigenvector_is_only_scaled_by_the_matrix() {
    for matrix in [
        "[[1, 2], [3, 4]]",
        "[[1, 1], [1, 0]]",
        "[[0, -1], [1, 0]]",
        "[[a, 0], [0, b]]",
        "[[1, 2, 0], [0, 3, 0], [2, -4, 2]]",
    ] {
        let pairs = eigenpairs(matrix);
        assert!(pairs.len() >= 2, "{matrix}: {pairs:?}");
        for (value, vector) in &pairs {
            let residue = simplify(&format!(
                "expand({matrix} . {vector} - ({value}) * {vector})"
            ));
            assert!(
                residue == "[0, 0]" || residue == "[0, 0, 0]",
                "{matrix}, w = {value}, v = {vector}: {residue}"
            );
        }
    }
}

#[test]
fn eigenvectors_follows_the_order_of_eigenvalues() {
    for matrix in [
        "[[1, 2], [3, 4]]",
        "[[0, -1], [1, 0]]",
        "[[1, 2, 0], [0, 3, 0], [2, -4, 2]]",
        "[[a, 0], [0, b]]",
    ] {
        let listed: Vec<String> = eigenpairs(matrix)
            .into_iter()
            .map(|(value, _)| format!("w = {value}"))
            .collect();
        assert_eq!(
            format!("[{}]", listed.join(", ")),
            simplify(&format!("eigenvalues({matrix})")),
            "{matrix}"
        );
    }
}

#[test]
fn an_eigenvector_is_reached_with_element() {
    assert_eq!(
        simplify("element(element(element(eigenvectors([[2, 0], [0, 3]]), 1), 2), 2)"),
        "1"
    );
}

#[test]
fn eigenvectors_of_a_symbol_stays() {
    assert_eq!(simplify("eigenvectors(A)"), "eigenvectors(A)");
}

#[test]
fn eigenvectors_needs_a_square_matrix() {
    for (input, message) in [
        (
            "eigenvectors([[1, 2, 3], [4, 5, 6]])",
            "eigenvectors: requires a square matrix, got 2×3",
        ),
        (
            "eigenvectors([1, 2])",
            "eigenvectors: requires a square matrix, got a vector",
        ),
    ] {
        let got = simplify(input);
        assert!(got.contains(message), "{input}: {got}");
    }
}
