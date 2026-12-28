//! What can be plotted, and how.
//! The curve's expressions are checked by their values, not their shape.

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name};
use acas_plot::{Angle, CurveKind, PlotError, classify, compile};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn kind(text: &str) -> CurveKind {
    classify(&typed(text)).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn value(f: &Expr, vars: &[&Name], args: &[f64]) -> f64 {
    let vars: Vec<Name> = vars.iter().map(|v| (*v).clone()).collect();
    compile(f, &vars, Angle::Radian)
        .unwrap_or_else(|e| panic!("{f:?}: {e}"))
        .eval(args)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * b.abs().max(1.0)
}

/// Asserts an explicit curve in `var` whose value at `at` is `expected`.
#[track_caller]
fn assert_explicit(text: &str, var: &str, at: f64, expected: f64) {
    match kind(text) {
        CurveKind::Explicit { f, var: v } => {
            assert_eq!(v.as_str(), var, "{text}");
            let got = value(&f, &[&v], &[at]);
            assert!(close(got, expected), "{text} at {at}: {got} ≠ {expected}");
        }
        other => panic!("{text}: {other:?}"),
    }
}

/// Asserts an implicit curve in `(x, y)` whose function is zero at `on` and not at `off`.
#[track_caller]
fn assert_implicit(text: &str, x: &str, y: &str, on: [f64; 2], off: [f64; 2]) {
    match kind(text) {
        CurveKind::Implicit {
            f, x: hx, y: vy, ..
        } => {
            assert_eq!((hx.as_str(), vy.as_str()), (x, y), "{text}");
            let at_on = value(&f, &[&hx, &vy], &on);
            assert!(at_on.abs() < 1e-12, "{text} at {on:?}: {at_on}");
            let at_off = value(&f, &[&hx, &vy], &off);
            assert!(at_off.abs() > 1e-6, "{text} at {off:?}: {at_off}");
        }
        other => panic!("{text}: {other:?}"),
    }
}

#[track_caller]
fn assert_refused(text: &str, what: &str) {
    assert_eq!(
        classify(&typed(text)),
        Err(PlotError::Unsupported(what.to_string())),
        "{text}"
    );
}

#[test]
fn an_expression_in_one_variable_is_explicit() {
    assert_explicit("x^2", "x", 3.0, 9.0);
    assert_explicit("sin(x)/x", "x", 1.0, 1f64.sin());
}

#[test]
fn the_variable_need_not_be_x() {
    assert_explicit("a^2 + 1", "a", 2.0, 5.0);
    assert_explicit("t", "t", 0.5, 0.5);
}

#[test]
fn constants_are_not_variables() {
    assert_explicit(
        "pi*x + e",
        "x",
        1.0,
        std::f64::consts::PI + std::f64::consts::E,
    );
}

#[test]
fn a_constant_is_a_horizontal_line_in_x() {
    assert_explicit("3", "x", 7.0, 3.0);
    assert_explicit("2*pi", "x", -1.0, 2.0 * std::f64::consts::PI);
}

#[test]
fn y_equals_f_is_explicit_either_way_round() {
    assert_explicit("y = x^2", "x", 3.0, 9.0);
    assert_explicit("x^2 = y", "x", 3.0, 9.0);
    assert_explicit("y = 4", "x", 0.0, 4.0);
    assert_explicit("y = a^3", "a", 2.0, 8.0);
}

#[test]
fn other_equations_are_implicit() {
    assert_implicit("x^2 + y^2 = 1", "x", "y", [0.6, 0.8], [0.0, 0.0]);
    assert_implicit("x*y = 1", "x", "y", [2.0, 0.5], [1.0, 2.0]);
    // y on both sides is not a function of x.
    assert_implicit("y = x + y^2", "x", "y", [-2.0, 2.0], [1.0, 1.0]);
}

#[test]
fn an_implicit_curve_puts_x_across_else_the_first_name() {
    assert_implicit("y^2 = x", "x", "y", [4.0, 2.0], [1.0, 2.0]);
    assert_implicit("b = a^2 + b^3", "a", "b", [0.0, 1.0], [1.0, 1.0]);
    assert_implicit("u*x = 1", "x", "u", [2.0, 0.5], [1.0, 2.0]);
}

#[test]
fn an_equation_in_one_variable_is_implicit_with_y() {
    // `x^2 = 4` is the two vertical lines x = ±2.
    assert_implicit("x^2 = 4", "x", "y", [2.0, 5.0], [1.0, 5.0]);
}

#[test]
fn an_equation_in_y_alone_keeps_y_up() {
    // The horizontal line y = 3, not the vertical line x = 3.
    assert_implicit("2y = 6", "x", "y", [5.0, 3.0], [3.0, 5.0]);
    assert_implicit("y^2 = 4", "x", "y", [5.0, -2.0], [2.0, 5.0]);
    assert_implicit("abs(y) = 3", "x", "y", [5.0, -3.0], [3.0, 5.0]);
}

#[test]
fn a_restricted_equation_in_y_alone_keeps_y_up() {
    assert_implicit("[y^2 = 4, y > 0]", "x", "y", [5.0, 2.0], [2.0, 5.0]);
}

#[test]
fn a_two_vector_in_one_variable_is_parametric() {
    match kind("[cos(t), sin(t)]") {
        CurveKind::Parametric { x, y, param } => {
            assert_eq!(param.as_str(), "t");
            assert!(close(value(&x, &[&param], &[0.0]), 1.0));
            assert!(close(value(&y, &[&param], &[0.0]), 0.0));
        }
        other => panic!("{other:?}"),
    }
    match kind("[x, sin(x)]") {
        CurveKind::Parametric { param, .. } => assert_eq!(param.as_str(), "x"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_expression_in_two_variables_is_a_surface_and_refused() {
    // Two variables make it a surface, which the plot refuses.
    assert_refused("a^2 + b", "a surface");
    assert_refused("x*y", "a surface");
}

#[test]
fn three_variables_are_refused() {
    assert_refused("x + y + z", "three or more variables");
    assert_refused("x + y = z", "three or more variables");
}

#[test]
fn not_equal_and_definitions_are_refused() {
    assert_refused("x /= 1", "an inequality");
    assert_refused("f(x) := x^2", "a definition");
}

#[test]
fn other_vectors_and_matrices_are_refused() {
    assert_refused("[x, y]", "a vector");
    assert_refused("[x, x^2, x^3]", "a vector");
    assert_refused("[[1, x], [x, 1]]", "a matrix");
}

#[test]
fn a_numeric_pair_is_a_point() {
    assert!(matches!(kind("[1, 2]"), CurveKind::Points { pairs } if pairs.len() == 1));
    assert!(matches!(kind("[pi, 1/2]"), CurveKind::Points { pairs } if pairs.len() == 1));
}

#[test]
fn a_matrix_of_numeric_pairs_is_a_point_set() {
    assert!(
        matches!(kind("[[1, 2], [3, 4], [5, 6]]"), CurveKind::Points { pairs } if pairs.len() == 3)
    );
}

#[test]
fn an_integer_parameter_is_refused_and_an_arbitrary_constant_is_not() {
    // A curve would draw the parameter as a continuous variable.
    for text in ["x = 2*pi*@n1 + pi/6", "x = pi*@n1", "@n1", "[@n1, 2*@n1]"] {
        assert_refused(text, "an integer parameter");
    }
    assert!(classify(&typed("y = 27 - @1")).is_ok());
}

#[test]
fn a_ragged_list_is_not_a_curve() {
    for text in ["[[1, 2], [3]]", "[1, [2, 3]]", "[[x = 1], [x = 2]]"] {
        assert!(classify(&typed(text)).is_err(), "{text}");
    }
}
