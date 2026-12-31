//! `piecewise(v1, c1, …[else])` in the evaluator: the first case whose relation holds gives the
//! value, the final value is the else, and no case is a gap. Values are compared with a relative
//! tolerance, never as exact floats.

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Head, Name};
use acas_plot::{Angle, CurveKind, View, classify, compile, eval_const, sample_explicit};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn vars(names: &[&str]) -> Vec<Name> {
    names.iter().map(|name| Name::new(*name)).collect()
}

/// The value of `text` over `names` at `args`, in radians.
fn value(text: &str, names: &[&str], args: &[f64]) -> f64 {
    compile(&typed(text), &vars(names), Angle::Radian)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .eval(args)
}

fn error_of(expr: &Expr, names: &[&str]) -> String {
    match compile(expr, &vars(names), Angle::Radian) {
        Ok(_) => panic!("{expr:?} compiled"),
        Err(error) => error.to_string(),
    }
}

#[track_caller]
fn assert_value(text: &str, names: &[&str], args: &[f64], expected: f64) {
    let actual = value(text, names, args);
    assert!(
        actual == expected || (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0),
        "{text} at {args:?}: {actual} ≠ {expected}"
    );
}

#[track_caller]
fn assert_gap(text: &str, names: &[&str], args: &[f64]) {
    let actual = value(text, names, args);
    assert!(actual.is_nan(), "{text} at {args:?}: {actual} is not NaN");
}

#[test]
fn the_case_whose_condition_holds_gives_the_value() {
    assert_value("piecewise(x^2, x < 0, x)", &["x"], &[-2.0], 4.0);
    assert_value("piecewise(x^2, x < 0, x)", &["x"], &[3.0], 3.0);
}

#[test]
fn the_first_case_that_holds_wins() {
    assert_value("piecewise(1, x > 0, 2, x > 1)", &["x"], &[2.0], 1.0);
    assert_value("piecewise(1, x > 1, 2, x > 0)", &["x"], &[2.0], 1.0);
    assert_value("piecewise(1, x > 1, 2, x > 0)", &["x"], &[0.5], 2.0);
}

#[test]
fn a_final_value_is_the_else() {
    assert_value("piecewise(1, x > 0, 2, x > 1, 3)", &["x"], &[-1.0], 3.0);
    assert_value("piecewise(1, x > 0, 3)", &["x"], &[1.0], 1.0);
}

#[test]
fn no_case_and_no_else_is_a_gap() {
    assert_gap("piecewise(1, x > 0)", &["x"], &[-1.0]);
    assert_gap("piecewise(1, x > 0, 2, x > 1)", &["x"], &[-1.0]);
}

#[test]
fn each_relation_compares_the_values_of_its_sides() {
    // (relation, a value where it holds, a value where it does not): the value is 1 or 0.
    for (relation, holds, fails) in [
        ("x = 2", 2.0, 2.5),
        ("x /= 2", 2.5, 2.0),
        ("x < 2", 1.5, 2.0),
        ("x <= 2", 2.0, 2.5),
        ("x > 2", 2.5, 2.0),
        ("x >= 2", 2.0, 1.5),
    ] {
        let text = format!("piecewise(1, {relation}, 0)");
        assert_value(&text, &["x"], &[holds], 1.0);
        assert_value(&text, &["x"], &[fails], 0.0);
    }
}

#[test]
fn a_side_that_is_not_a_number_makes_the_condition_false() {
    assert_value("piecewise(1, sqrt(x) > 0, 2)", &["x"], &[-1.0], 2.0);
    assert_value("piecewise(1, sqrt(x) /= 0, 2)", &["x"], &[-1.0], 2.0);
    assert_gap("piecewise(1, sqrt(x) = 0)", &["x"], &[-1.0]);
}

#[test]
fn a_case_that_is_not_chosen_does_not_leak_its_value() {
    assert_value("piecewise(ln(x), x > 0, 0)", &["x"], &[-1.0], 0.0);
    assert_value("piecewise(0, x < 0, ln(x))", &["x"], &[-1.0], 0.0);
    assert_value("piecewise(0, x < 0, 1/x)", &["x"], &[-1.0], 0.0);
}

#[test]
fn a_condition_between_constants_picks_its_case_with_no_variable() {
    assert_value("piecewise(x, 2 /= -1, 0)", &["x"], &[7.0], 7.0);
    assert_value("piecewise(x, 2 = -1, 0)", &["x"], &[7.0], 0.0);
    let constant = eval_const(&typed("piecewise(1, 2 > 1, 3)"), Angle::Radian);
    assert_eq!(constant.expect("a constant"), 1.0);
}

#[test]
fn a_piecewise_inside_a_complex_part_compiles() {
    assert_value("re(piecewise(x, x < 0, 2*x))", &["x"], &[-2.0], -2.0);
    assert_value("re(piecewise(x, x < 0, 2*x))", &["x"], &[3.0], 6.0);
}

#[test]
fn the_geometric_sum_answer_agrees_with_the_sum_and_holds_at_the_special_case() {
    let sum = "piecewise(4, r = 1, (r - r^5)/(1 - r), r /= 1)";
    assert_value(sum, &["r"], &[1.0], 4.0);
    assert_value(sum, &["r"], &[2.0], 30.0);
    assert_value(sum, &["r"], &[0.5], 0.9375);
    assert_value(sum, &["r"], &[-1.0], 0.0);
}

#[test]
fn a_value_or_a_condition_the_evaluator_cannot_compute_is_refused() {
    assert_eq!(
        error_of(&typed("piecewise(erf(x), x < 0, 1)"), &["x"]),
        "cannot plot erf"
    );
    assert_eq!(
        error_of(&typed("piecewise(1, erf(x) < 0, 2)"), &["x"]),
        "cannot plot erf"
    );
    assert_eq!(
        error_of(&typed("piecewise(a, x < 0, 1)"), &["x"]),
        "cannot plot: a is not a plot variable"
    );
}

#[test]
fn a_condition_that_is_not_a_relation_is_refused() {
    let one = Expr::Int(1.into());
    let x = Expr::Sym(Name::new("x"));
    let call = Expr::Node(
        Head::Fn(Name::new("piecewise")),
        vec![one.clone(), x, Expr::Int(2.into())],
    );
    assert_eq!(error_of(&call, &["x"]), "cannot plot a condition");
}

#[test]
fn the_variable_of_a_condition_is_a_plot_variable() {
    let expr = typed("piecewise(x^2, x < 0, x)");
    match classify(&expr) {
        Ok(CurveKind::Explicit { var, .. }) => assert_eq!(var.as_str(), "x"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_region_no_case_covers_is_a_gap_in_the_curve() {
    let compiled = compile(
        &typed("piecewise(x, x < 0, x + 5, x > 2)"),
        &vars(&["x"]),
        Angle::Radian,
    )
    .expect("compiles");
    let view = View {
        x: (-1.0, 3.0),
        y: (-2.0, 9.0),
    };
    let lines = sample_explicit(&compiled, &view, (800, 600));
    assert_eq!(lines.len(), 2, "{lines:?}");
    for [x, _] in lines.iter().flatten() {
        assert!(*x < 0.0 || *x > 2.0, "a point at x = {x} inside the gap");
    }
    assert!(lines[0].iter().all(|p| p[0] < 0.0));
    assert!(lines[1].iter().all(|p| p[0] > 2.0));
}

#[test]
fn an_and_condition_holds_where_all_its_relations_do() {
    let text = "piecewise(x^2, x > 0 and x < 1, 0)";
    assert_value(text, &["x"], &[0.5], 0.25);
    assert_value(text, &["x"], &[2.0], 0.0);
    assert_value(text, &["x"], &[-1.0], 0.0);
}

#[test]
fn an_or_condition_holds_where_one_of_its_relations_does() {
    let text = "piecewise(1, x < 0 or x > 1)";
    assert_value(text, &["x"], &[-1.0], 1.0);
    assert_value(text, &["x"], &[2.0], 1.0);
    assert_gap(text, &["x"], &[0.5]);
}

#[test]
fn a_nan_side_makes_only_its_own_relation_false() {
    let text = "piecewise(1, sqrt(x) > 1 or x < -5, 2)";
    assert_value(text, &["x"], &[-10.0], 1.0);
    assert_value(text, &["x"], &[-1.0], 2.0);
    assert_value(
        "piecewise(1, sqrt(x) >= 0 and x < 5, 2)",
        &["x"],
        &[-1.0],
        2.0,
    );
}

#[test]
fn a_chain_is_a_condition() {
    assert_value("piecewise(1, 0 < x < 1)", &["x"], &[0.5], 1.0);
    assert_gap("piecewise(1, 0 < x < 1)", &["x"], &[2.0]);
}
