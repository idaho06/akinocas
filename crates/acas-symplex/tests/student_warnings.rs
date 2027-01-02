//! Warnings for answers that a reader may not expect: a result that is unbounded or undefined, a
//! definite integral over a point where its integrand is not defined, and a principal root where
//! a real one exists. Every case runs in both evaluation orders.

mod common;
use common::*;

use acas_engine::{
    Branch, CancelToken, Domain, EngineOp, EngineOutput, EvalOrder, EvalSettings, SimplifyOptions,
    run_ordered,
};
use acas_symplex::SymplexEngine;

const ORDERS: [EvalOrder; 2] = [EvalOrder::Whole, EvalOrder::InnermostFirst];

const UNBOUNDED: &str = "`±∞` (`zoo`) is unbounded with no sign, as in 1/0";
const UNDEFINED: &str = "`?` (`nan`) is undefined, as in 0/0";
const POLE: &str = "the integrand is not defined at x = ";
const REAL_ROOT: &str = "the real root is ";

fn simplify_with(text: &str, branch: Branch) -> EngineOp {
    EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions {
            branch,
            ..Default::default()
        },
    }
}

fn simplify(text: &str) -> EngineOp {
    simplify_with(text, Branch::Principal)
}

fn approximate(text: &str) -> EngineOp {
    EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    }
}

/// The warning of `op` in each evaluation order, `""` where it has none.
fn warnings(op: &EngineOp, settings: &EvalSettings) -> [String; 2] {
    ORDERS.map(|order| {
        let mut req = request(op.clone(), settings.clone());
        req.order = order;
        let response = run_ordered(&mut SymplexEngine::new(), &req, &CancelToken::new());
        let EngineOutput { warning, .. } = response.unwrap_or_else(|e| panic!("{op:?}: {e:?}"));
        warning.unwrap_or_default().into()
    })
}

/// Asserts that `op` warns, holding `part` exactly once.
#[track_caller]
fn assert_warns(op: EngineOp, part: &str) {
    for warning in warnings(&op, &EvalSettings::default()) {
        assert_eq!(warning.matches(part).count(), 1, "{op:?}: {warning:?}");
    }
}

/// Asserts that `op` gives no warning holding `part`.
#[track_caller]
fn assert_silent_with(op: EngineOp, settings: &EvalSettings, part: &str) {
    for warning in warnings(&op, settings) {
        assert!(!warning.contains(part), "{op:?}: {warning:?}");
    }
}

#[track_caller]
fn assert_silent(op: EngineOp, part: &str) {
    assert_silent_with(op, &EvalSettings::default(), part);
}

#[test]
fn an_unbounded_result_is_explained() {
    for text in ["1/0", "cot(0)", "tan(pi/2)", "[1/0, 1/0]"] {
        assert_warns(simplify(text), UNBOUNDED);
    }
    assert_warns(approximate("1/0"), UNBOUNDED);
}

#[test]
fn an_undefined_result_is_explained() {
    assert_warns(simplify("0/0"), UNDEFINED);
    assert_warns(approximate("0/0"), UNDEFINED);
}

#[test]
fn a_value_that_was_already_there_is_silent() {
    for text in ["zoo", "nan", "nan + 1", "zoo*x", "1 + 1", "inf"] {
        assert_silent(simplify(text), "(`zoo`)");
        assert_silent(simplify(text), "(`nan`)");
    }
}

#[test]
fn a_pole_inside_the_interval_is_named_when_divergence_is_not_proven() {
    let op = simplify("int(x^x/sqrt(abs(x-1)), x, 1/2, 3/2)");
    assert_warns(op.clone(), &format!("{POLE}1"));
    assert_warns(op.clone(), "inside the interval");
    assert_silent(op, "diverges");
}

#[test]
fn an_integral_that_answers_or_has_no_pole_is_silent() {
    for text in [
        "int(sin(x)/x, x, -1, 1)",
        "int(1/sqrt(x), x, 0, 1)",
        "int(x^x, x, 1, 2)",
        "int(1/x^2, x)",
        "int(1/x^2, x, a, b)",
        "int(1/x^2, x, 1, 2)",
        "int(1/x^b, x, 0, 1)",
    ] {
        assert_silent(simplify(text), POLE);
    }
}

#[test]
fn a_principal_root_names_the_real_one() {
    for (text, root) in [
        ("(-8)^(1/3)", "-2"),
        ("(-8)^(2/3)", "4"),
        ("(-32)^(1/5)", "-2"),
        ("1 + (-8)^(1/3)", "-2"),
    ] {
        assert_warns(simplify(text), &format!("{REAL_ROOT}{root}"));
        assert_warns(simplify(text), "Simplify with Branch Real");
    }
    assert_warns(simplify("(-2)^(1/3)"), REAL_ROOT);
    assert_warns(approximate("(-8)^(1/3)"), &format!("{REAL_ROOT}-2"));
    assert_warns(
        EngineOp::Check(typed("(-8)^(1/3) = -2")),
        &format!("{REAL_ROOT}-2"),
    );
}

#[test]
fn a_root_with_no_surprise_is_silent() {
    for text in [
        "8^(1/3)",
        "sqrt(-4)",
        "x^(1/3)",
        "(-8)^2",
        "solve(x^3 = -8, x)",
    ] {
        assert_silent(simplify(text), REAL_ROOT);
    }
    for branch in [Branch::Real, Branch::Any] {
        assert_silent(simplify_with("(-8)^(1/3)", branch), REAL_ROOT);
    }
    let complex = EvalSettings {
        domain: Domain::Complex,
        ..Default::default()
    };
    assert_silent_with(simplify("(-8)^(1/3)"), &complex, REAL_ROOT);
}

#[test]
fn a_value_in_an_unused_branch_is_silent() {
    for text in [
        "piecewise(2, 1 = 1, 1/0)",
        "piecewise(m, 1 = 1, (r - r^(m + 1))/(1 - 1))",
    ] {
        assert_silent(simplify(text), "(`zoo`)");
        assert_silent(simplify(text), "(`nan`)");
    }
}

// ---- arguments of the wrong kind ----

#[test]
fn a_function_of_a_number_left_holding_a_list_is_named() {
    for (text, name) in [
        ("abs([3, 4])", "abs"),
        ("abs([[1,2],[3,4]])", "abs"),
        ("sqrt([4, 9])", "sqrt"),
        ("sin([0, pi])", "sin"),
        ("ln([1, e])", "ln"),
        ("exp([[1,0],[0,1]])", "exp"),
        ("floor([3/2, 2])", "floor"),
        ("sign([-1, 1])", "sign"),
        ("re([1+i, 2])", "re"),
        ("mod([5, 7], 2)", "mod"),
        ("comb([4, 5], 2)", "comb"),
        ("[1, 2]!", "!"),
    ] {
        let part = format!("`{name}` takes a number, not a ");
        assert_warns(simplify(text), &part);
        assert_warns(approximate(text), &part);
    }
}

#[test]
fn the_absolute_value_of_a_vector_points_to_its_length() {
    assert_warns(simplify("abs([3, 4])"), "the length of a vector is `norm`");
    assert_silent(simplify("sqrt([4, 9])"), "`norm`");
}

#[test]
fn a_list_command_that_can_never_build_its_list_is_named() {
    for (text, name) in [
        ("vector(p^2, p, [x^4+3])", "vector"),
        ("vector(k, k, 1/2)", "vector"),
        ("iterate(x^2, x, 2, -1)", "iterate"),
        ("iterate(x^2, x, 2, 3/2)", "iterate"),
        ("iterates(x^2, x, 2, [3])", "iterates"),
    ] {
        assert_warns(simplify(text), &format!("`{name}` needs "));
    }
}

#[test]
fn an_argument_that_may_still_get_a_value_stays_silent() {
    for text in [
        "vector(k, k, n)",
        "vector(k, k, 1, n)",
        "iterate(x^2, x, 2, n)",
        "iterates(x^2, x, 2, n)",
        "vector(k, k, 1, 5/2)",
        "abs(x)",
        "[sin(x), abs(-3), mod(5, 2)]",
        "2 [1, 2] + [3, 4]",
        "det([[1,2],[3,4]])",
        "element([1, 2], 1)",
        "dimension([1, 2])",
    ] {
        assert_silent(simplify(text), "takes a number");
        assert_silent(simplify(text), " needs ");
    }
}

const SINGULAR: &str = "the matrix is singular, so it has no inverse";

#[test]
fn the_inverse_of_a_singular_matrix_says_why_it_stays() {
    for text in [
        "[[1,2],[2,4]]^-1",
        "[[1,2],[2,4]]^-2",
        "1/[[1,2],[2,4]]",
        "3/[[1,2],[2,4]]",
        "[[a,b],[2a,2b]]^-1",
    ] {
        assert_warns(simplify(text), SINGULAR);
    }
}

#[test]
fn only_a_square_matrix_has_an_inverse() {
    for text in ["[[1,2,3],[4,5,6]]^-1", "1/[[1,2,3],[4,5,6]]"] {
        assert_warns(
            simplify(text),
            "only a square matrix has an inverse; this one is 2x3",
        );
    }
    for text in ["[1,2]^-1", "1/[1,2]"] {
        assert_warns(
            simplify(text),
            "only a square matrix has an inverse, not a vector of 2",
        );
    }
}

#[test]
fn an_inverse_that_is_not_known_to_be_missing_stays_silent() {
    for text in [
        "[[1,2],[3,4]]^-1",
        "1/[[1,2],[3,4]]",
        "[[element(B,r,1),2],[2,4]]^-1",
        "[[a,b],[c,d]]^-1",
        "A^-1",
    ] {
        assert_silent(simplify(text), "inverse");
    }
}

#[test]
fn a_matrix_plus_a_number_points_to_the_identity() {
    for (text, part) in [
        (
            "[[1,2],[3,4]]+1",
            "a matrix and a number cannot be added; use 1*identity_matrix(2)",
        ),
        (
            "[[1,2],[3,4]]-1",
            "a matrix and a number cannot be added; use -1*identity_matrix(2)",
        ),
        (
            "a+[[1,2],[3,4]]",
            "a matrix and a number cannot be added; use a*identity_matrix(2)",
        ),
        (
            "[[1,2,3],[4,5,6]]+1",
            "a matrix and a number cannot be added",
        ),
        ("[1,2]+1", "a vector and a number cannot be added"),
    ] {
        assert_warns(simplify(text), part);
    }
    for text in ["[[1,2,3],[4,5,6]]+1", "[1,2]+1"] {
        assert_silent(simplify(text), "identity_matrix");
    }
    for text in [
        "[[1,2],[3,4]]+[[1,2],[3,4]]",
        "2*[[1,2],[3,4]]",
        "x+1",
        "det([[1,2],[3,4]])+1",
    ] {
        assert_silent(simplify(text), "cannot be added");
    }
}

#[test]
fn exact_eigenvalues_that_are_polynomial_roots_point_to_approximate() {
    let part = "the exact values are roots of a polynomial; Approximate gives them as numbers";
    let matrix = "[[1,2,3],[4,5,6],[7,8,10]]";
    for name in ["eigenvalues", "eigenvectors"] {
        assert_warns(simplify(&format!("{name}({matrix})")), part);
        assert_silent(approximate(&format!("{name}({matrix})")), part);
        assert_silent(simplify(&format!("{name}([[2,1],[1,2]])")), part);
    }
}

#[test]
fn a_symbolic_power_of_a_matrix_asks_for_a_declaration() {
    let part = "to get a formula, declare n :∈ Integer (0, inf)";
    assert_warns(simplify("[[2,1],[1,2]]^n"), part);
    assert_warns(
        simplify("[[2,1],[1,2]]^k"),
        "to get a formula, declare k :∈ Integer (0, inf)",
    );
    for text in ["[[2,1],[1,2]]^2", "x^n", "[[2,1],[1,2]]^(1/3)"] {
        assert_silent(simplify(text), "to get a formula");
    }
    let settings = declared(EvalSettings::default(), &["n integer", "n > 0"]);
    assert_silent_with(simplify("[[0,1],[0,0]]^n"), &settings, "to get a formula");
}
