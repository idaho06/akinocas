//! The exponential, logarithm and square root of a square matrix: their values, the calls that
//! stay as typed with the reason, and their numbers under Approximate and in degree mode.

mod common;
use common::*;

use acas_engine::{AngleUnit, EngineOp, EngineOutput, EvalSettings, FactorAmount, SimplifyOptions};
use acas_expr::build::int;
use acas_expr::build::sym;
use acas_expr::{Expr, Head, print_canonical, substitute};

const ROTATION: &str = "t*[[0,-1],[1,0]]";
const GENERAL: &str = "[[1,2,3],[4,5,6],[7,8,10]]";
const TOO_LONG: &str = "the exact matrix is too long to read";
const ADVICE: &str = "Approximate gives its numbers";

fn simplify_op(expr: Expr) -> EngineOp {
    EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    }
}

fn output(op: EngineOp, settings: EvalSettings) -> EngineOutput {
    let shown = format!("{op:?}");
    run(op, settings).unwrap_or_else(|error| panic!("{shown}: {error:?}"))
}

/// The canonical text of the one result of Simplify, and its warning.
fn simplified(text: &str) -> (String, String) {
    let output = output(simplify_op(typed(text)), EvalSettings::default());
    assert_eq!(output.results.len(), 1, "{text}: {:?}", output.results);
    (
        print_canonical(&output.results[0]),
        output.warning.map(String::from).unwrap_or_default(),
    )
}

/// Asserts that `text` and `expected` simplify to the same value, without a warning.
#[track_caller]
fn assert_equal(text: &str, expected: &str) {
    assert_eq!(
        simplified(text),
        (simplified(expected).0, String::new()),
        "{text}"
    );
}

/// Asserts that `text` stays as typed and warns with `part`.
#[track_caller]
fn assert_stays(text: &str, part: &str) {
    let (result, warning) = simplified(text);
    assert_eq!(result, print_canonical(&typed(text)), "{text}");
    assert!(warning.contains(part), "{text}: {warning:?}");
}

#[test]
fn the_exponential_of_a_matrix() {
    assert_equal("exp([[0,0],[0,0]])", "[[1,0],[0,1]]");
    assert_equal("exp([[1,0],[0,2]])", "[[exp(1),0],[0,exp(2)]]");
    assert_equal("exp([[0,1],[0,0]])", "[[1,1],[0,1]]");
    assert_equal(
        &format!("exp({ROTATION})"),
        "[[cos(t),-sin(t)],[sin(t),cos(t)]]",
    );
}

#[test]
fn a_power_of_e_is_the_exponential() {
    for matrix in ["[[1,2],[3,4]]", "[[0,1],[0,0]]", ROTATION] {
        assert_equal(&format!("e^({matrix})"), &format!("exp({matrix})"));
        assert!(!simplified(&format!("exp({matrix})")).0.contains("exp([["));
    }
}

#[test]
fn the_square_root_of_a_matrix() {
    let matrix = "[[2,1],[1,2]]";
    assert_equal(&format!("sqrt({matrix})*sqrt({matrix})"), matrix);
    assert_equal(&format!("{matrix}^(1/2)"), &format!("sqrt({matrix})"));
    assert!(!simplified(&format!("sqrt({matrix})")).0.contains("sqrt([["));
}

#[test]
fn the_exponential_undoes_the_logarithm() {
    for matrix in ["[[2,1],[1,2]]", "[[1,1],[0,1]]"] {
        assert_equal(&format!("exp(ln({matrix}))"), matrix);
    }
    let logarithm = simplified("ln([[1,1],[0,1]])").0;
    assert_equal(&format!("exp({logarithm})"), "[[1,1],[0,1]]");
}

#[test]
fn a_check_takes_the_value() {
    let op = EngineOp::Check(typed("exp([[0,1],[0,0]]) = [[1,1],[0,1]]"));
    let output = output(op, EvalSettings::default());
    assert_eq!(print_canonical(&output.results[0]), "true");
}

#[test]
fn only_a_square_matrix_has_these_functions() {
    for name in ["exp", "ln", "sqrt"] {
        assert_stays(&format!("{name}([1,2])"), "takes a number, not a list");
        assert_stays(
            &format!("{name}([[1,2,3],[4,5,6]])"),
            "takes a number, not a matrix",
        );
    }
}

#[test]
fn a_missing_logarithm_or_square_root_says_why() {
    for (text, part) in [
        (
            "ln([[1,2],[2,4]])",
            "the matrix is singular, so it has no logarithm",
        ),
        (
            "sqrt([[0,1],[0,0]])",
            "no square root of this matrix was found",
        ),
        (
            "[[0,1],[0,0]]^(1/2)",
            "no square root of this matrix was found",
        ),
    ] {
        assert_stays(text, part);
        assert!(!simplified(text).1.contains("takes a number"), "{text}");
    }
}

/// A result shows up to 400 syntax nodes: the exponential of `[[1,2],[3,4]]` takes about 160, the
/// one of a general 2x2 matrix about 900.
#[test]
fn a_matrix_of_numbers_too_long_to_read_stays_and_points_to_approximate() {
    for text in [format!("exp({GENERAL})"), format!("sqrt({GENERAL})")] {
        assert_stays(&text, &format!("{TOO_LONG}; {ADVICE}"));
        assert!(!simplified(&text).1.contains("takes a number"), "{text}");
    }
}

/// Approximate has no numbers to give for a result that holds a name.
#[test]
fn a_matrix_with_names_too_long_to_read_does_not_point_to_approximate() {
    let text = "exp([[a,b],[c,d]])";
    assert_stays(text, TOO_LONG);
    assert_eq!(simplified(text).1, TOO_LONG);
    assert_eq!(with_positive_n("[[a,b],[c,d]]^n").1, TOO_LONG);
}

#[test]
fn an_answer_that_divides_by_a_parameter_says_where_it_holds() {
    let (result, warning) = simplified("exp([[a,1],[0,b]])");
    assert!(!result.contains("piecewise"), "{result}");
    assert!(warning.contains("holds only where"), "{warning:?}");
}

/// The cells of a matrix result as numbers.
fn numbers(expr: &Expr) -> Vec<f64> {
    match expr {
        Expr::Node(Head::Matrix | Head::Vector, items) => items.iter().flat_map(numbers).collect(),
        cell => {
            let text = print_canonical(cell);
            vec![
                text.parse()
                    .unwrap_or_else(|_| panic!("not a number: {text}")),
            ]
        }
    }
}

fn approximated(expr: Expr, settings: EvalSettings) -> Vec<f64> {
    let op = EngineOp::Approximate { expr, digits: 12 };
    numbers(&output(op, settings).results[0])
}

type Square = [[f64; 3]; 3];

fn product(a: &Square, b: &Square) -> Square {
    let mut c = [[0.0; 3]; 3];
    for (i, row) in c.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    c
}

/// The exponential by its power series on `a / 2^10`, squared ten times.
fn series_exp(a: Square) -> Vec<f64> {
    let small = a.map(|row| row.map(|x| x / 1024.0));
    let mut sum = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut term = sum;
    for n in 1..20 {
        term = product(&term, &small).map(|row| row.map(|x| x / f64::from(n)));
        for (total, add) in sum.iter_mut().flatten().zip(term.iter().flatten()) {
            *total += add;
        }
    }
    for _ in 0..10 {
        sum = product(&sum, &sum);
    }
    sum.into_iter().flatten().collect()
}

#[test]
fn approximate_gives_the_numbers_of_a_long_exponential() {
    let got = approximated(typed(&format!("exp({GENERAL})")), EvalSettings::default());
    let expected = series_exp([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 10.0]]);
    assert_eq!(got.len(), 9, "{got:?}");
    for (x, y) in got.iter().zip(&expected) {
        assert!((x - y).abs() <= 1e-7 * y.abs(), "{got:?} {expected:?}");
    }
}

#[test]
fn the_rotation_has_the_same_value_in_degree_mode() {
    let degrees = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let expected = [1.0_f64.cos(), -1.0_f64.sin(), 1.0_f64.sin(), 1.0_f64.cos()];
    for settings in [EvalSettings::default(), degrees] {
        let exact = output(
            simplify_op(typed(&format!("exp({ROTATION})"))),
            settings.clone(),
        );
        let at_one = substitute(&exact.results[0], &[(sym("t"), int(1))]);
        for got in [
            approximated(at_one, settings.clone()),
            approximated(typed("exp([[0,-1],[1,0]])"), settings.clone()),
        ] {
            assert_eq!(got.len(), 4, "{got:?}");
            for (x, y) in got.iter().zip(&expected) {
                assert!((x - y).abs() < 1e-9, "{:?} {got:?}", settings.angle_unit);
            }
        }
    }
}

fn approximate_op(text: &str) -> EngineOp {
    EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    }
}

#[test]
fn approximate_works_on_the_value_of_a_matrix_function() {
    for (text, expected) in [
        ("2*exp([[0,1],[0,0]]) + [[1,0],[0,1]]", "[[3, 2], [0, 3]]"),
        ("exp([[0,1],[0,0]])^2", "[[1, 2], [0, 1]]"),
        ("det(exp([[1,0],[0,2]]))", "20.08553692"),
    ] {
        let output = output(approximate_op(text), EvalSettings::default());
        assert_eq!(print_canonical(&output.results[0]), expected, "{text}");
    }
}

#[test]
fn approximate_works_on_a_long_exponential_inside_an_expression() {
    let once = approximated(typed(&format!("exp({GENERAL})")), EvalSettings::default());
    let twice = approximated(typed(&format!("2*exp({GENERAL})")), EvalSettings::default());
    assert_eq!(twice.len(), 9, "{twice:?}");
    for (x, y) in twice.iter().zip(&once) {
        assert!((x - 2.0 * y).abs() <= 1e-7 * x.abs(), "{twice:?} {once:?}");
    }
}

#[test]
fn approximate_does_not_point_to_itself() {
    for text in [
        "sqrt([[x,0],[0,y]])",
        "exp([[x,1],[0,x]])",
        "ln([[a,1],[0,b]])",
    ] {
        let output = output(approximate_op(text), EvalSettings::default());
        let warning = output.warning.map(String::from).unwrap_or_default();
        assert!(!warning.contains(TOO_LONG), "{text}: {warning}");
        let result = print_canonical(&output.results[0]);
        assert!(result.starts_with("[["), "{text}: {result}");
    }
}

#[test]
fn a_singular_matrix_with_a_long_square_root_says_that_it_is_long() {
    // The Gram matrix of `[1/b, 1/c, a/(b*c)]` and its cycles: its determinant is zero and its
    // square root exists.
    let matrix = "[[1/b^2 + 1/c^2 + a^2/(b^2*c^2), a/(b*c^2) + b/(a*c^2) + 1/(a*b), \
                  a/(b^2*c) + c/(a*b^2) + 1/(a*c)], [a/(b*c^2) + b/(a*c^2) + 1/(a*b), \
                  1/a^2 + 1/c^2 + b^2/(a^2*c^2), b/(a^2*c) + c/(a^2*b) + 1/(b*c)], \
                  [a/(b^2*c) + c/(a*b^2) + 1/(a*c), b/(a^2*c) + c/(a^2*b) + 1/(b*c), \
                  1/a^2 + 1/b^2 + c^2/(a^2*b^2)]]";
    let (_, warning) = simplified(&format!("sqrt({matrix})"));
    assert!(warning.contains(TOO_LONG), "{warning:?}");
    assert!(!warning.contains("no square root"), "{warning:?}");
}

/// Simplify on `text` with `n` declared a positive integer: the result and the warning.
fn with_positive_n(text: &str) -> (String, String) {
    let settings = declared(EvalSettings::default(), &["n integer", "n > 0"]);
    let output = output(simplify_op(typed(text)), settings);
    (
        print_canonical(&output.results[0]),
        output.warning.map(String::from).unwrap_or_default(),
    )
}

#[test]
fn a_symbolic_power_that_divides_by_a_parameter_says_where_it_holds() {
    let (result, warning) = with_positive_n("[[a,1],[0,b]]^n");
    assert!(result.starts_with("[["), "{result}");
    assert!(warning.contains("holds only where"), "{warning:?}");
}

#[test]
fn a_symbolic_power_too_long_to_read_stays() {
    let (result, warning) = with_positive_n("[[a,b],[c,d]]^n");
    assert_eq!(result, "[[a, b], [c, d]]^n");
    assert!(warning.contains(TOO_LONG), "{warning:?}");
}

#[test]
fn a_symbolic_power_of_numbers_gives_its_formula_without_a_warning() {
    for matrix in [
        "[[2,1],[1,2]]",
        "[[1,2],[2,4]]",
        "[[1,1],[0,1]]",
        "[[0,-1],[1,0]]",
        "[[1,2],[3,4]]",
    ] {
        let (result, warning) = with_positive_n(&format!("{matrix}^n"));
        assert!(result.starts_with("[["), "{result}");
        assert!(!result.contains("]]^n"), "{result}");
        assert_eq!(warning, "", "{matrix}");
    }
}

/// The warnings of Expand and Factor on `text`, as operations and as commands inside Simplify.
fn command_warnings(text: &str) -> [String; 4] {
    [
        EngineOp::Expand {
            expr: typed(text),
            vars: Vec::new(),
        },
        EngineOp::Factor {
            expr: typed(text),
            amount: FactorAmount::Rational,
            vars: Vec::new(),
        },
        simplify_op(typed(&format!("expand({text})"))),
        simplify_op(typed(&format!("factor({text})"))),
    ]
    .map(|op| {
        let output = output(op, EvalSettings::default());
        output.warning.map(String::from).unwrap_or_default()
    })
}

#[test]
fn expand_and_factor_say_why_a_matrix_function_stays() {
    for (text, part) in [
        ("exp([[a,b],[c,d]])", TOO_LONG),
        (
            "ln([[1,2],[2,4]])",
            "the matrix is singular, so it has no logarithm",
        ),
        (
            "[[0,1],[0,0]]^(1/2)",
            "no square root of this matrix was found",
        ),
        ("exp([[a,1],[0,b]])", "holds only where"),
    ] {
        for warning in command_warnings(text) {
            assert_eq!(warning.matches(part).count(), 1, "{text}: {warning:?}");
        }
    }
}
