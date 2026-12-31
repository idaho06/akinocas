//! The derivative of a `piecewise` at the points where its cases change: the value of the
//! derivative where the whole body is differentiable there, `nan` where it is not, and a warning
//! where that cannot be decided. Answers are checked by substituting points, so the checks do not
//! depend on the order of the cases.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineOutput, SimplifyOptions};
use acas_expr::{Expr, print_canonical, substitute};

fn simplify(expr: Expr) -> EngineOutput {
    run_default(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    })
    .unwrap_or_else(|e| panic!("{e:?}"))
}

/// The one result of `text`, which carries no note and no warning but the one that explains
/// an undefined case.
fn answer(text: &str) -> Expr {
    let mut out = simplify(typed(text));
    assert_eq!(out.note, None, "{text}: {out:?}");
    let warning = out.warning.as_deref().unwrap_or_default();
    assert!(
        warning.is_empty() || warning.starts_with("`?`"),
        "{text}: {out:?}"
    );
    assert_eq!(out.results.len(), 1, "{text}: {out:?}");
    out.results.remove(0)
}

/// The value of the answer of `text` at `x = point`, as canonical text.
fn at(text: &str, point: &str) -> String {
    let value = substitute(&answer(text), &[(typed("x"), typed(point))]);
    print_canonical(&simplify(value).results[0])
}

fn assert_values(text: &str, values: &[(&str, &str)]) {
    for (point, expected) in values {
        assert_eq!(&at(text, point), expected, "{text} at x = {point}");
    }
}

#[test]
fn a_point_case_that_breaks_continuity_has_no_derivative() {
    let text = "diff(piecewise(x^2 - 1, x = 1, x^3), x)";
    assert_eq!(
        print_canonical(&answer(text)),
        "piecewise(nan, x = 1, 3*x^2)"
    );
    assert_values("diff(piecewise(5, x = 0, sin(x)/x), x)", &[("0", "nan")]);
}

#[test]
fn a_point_case_that_fills_a_gap_has_the_limit_of_the_difference_quotient() {
    assert_values("diff(piecewise(1, x = 0, sin(x)/x), x)", &[("0", "0")]);
    // The branches of the derivative alone would give 0 at the point.
    assert_values(
        "diff(piecewise(1, x = 0, e^x), x)",
        &[("0", "1"), ("1", "e")],
    );
}

#[test]
fn a_jump_has_no_derivative() {
    for text in [
        "diff(piecewise(1, x < 0, 2), x)",
        "diff(piecewise(1, x <= 0, 2), x)",
    ] {
        assert_values(text, &[("-1", "0"), ("0", "nan"), ("1", "0")]);
    }
}

#[test]
fn a_corner_has_no_derivative() {
    assert_values(
        "diff(piecewise(-x, x < 0, x), x)",
        &[("-2", "-1"), ("0", "nan"), ("2", "1")],
    );
}

#[test]
fn a_smooth_joint_keeps_the_branches() {
    assert_eq!(
        print_canonical(&answer("diff(piecewise(x^2, x < 0, x^3), x)")),
        "piecewise(2*x, x < 0, 3*x^2)"
    );
}

#[test]
fn the_whole_body_decides_not_the_piecewise_alone() {
    // `x*sign` is `abs`, with a corner; `x^2*sign` is smooth at 0.
    assert_values("diff(x*piecewise(-1, x < 0, 1), x)", &[("0", "nan")]);
    assert_values("diff(x^2*piecewise(-1, x < 0, 1), x)", &[("0", "0")]);
}

#[test]
fn every_breakpoint_is_checked() {
    let nested = "diff(piecewise(0, x < -1, piecewise(1, x > 1, 0)), x)";
    assert_values(nested, &[("-1", "0"), ("1", "nan")]);
    assert_values(
        "diff(piecewise(1, x^2 < 1, 0), x)",
        &[("-1", "nan"), ("0", "0"), ("1", "nan")],
    );
}

#[test]
fn a_higher_order_is_checked_one_order_at_a_time() {
    assert_values("diff(piecewise(-x^2, x < 0, x^2), x)", &[("0", "0")]);
    assert_values("diff(piecewise(-x^2, x < 0, x^2), x, 2)", &[("0", "nan")]);
}

#[test]
fn a_condition_on_a_parameter_only_stays_branch_by_branch() {
    assert_eq!(
        print_canonical(&answer("diff(piecewise(a*x, a > 0, x), x)")),
        "piecewise(a, a > 0, 1)"
    );
}

#[test]
fn an_undecided_breakpoint_is_named_in_a_warning() {
    // Differentiable at `x = a` only for `a = 1`.
    let out = simplify(typed("diff(piecewise(x, x < a, x^2), x)"));
    assert_eq!(
        out.warning.as_deref(),
        Some("differentiability at x = a is not checked"),
        "{out:?}"
    );
}

#[test]
fn breakpoints_that_repeat_without_end_are_not_checked_one_by_one() {
    let out = simplify(typed("diff(piecewise(1, sin(x) < 0, 0), x)"));
    assert_eq!(
        out.warning.as_deref(),
        Some("differentiability at the breakpoints is not checked"),
        "{out:?}"
    );
    assert_eq!(
        print_canonical(&out.results[0]),
        "piecewise(0, sin(x) < 0, 0)"
    );
}

#[test]
fn a_smooth_joint_at_a_symbolic_point_keeps_the_branches() {
    let got = print_canonical(&answer("diff(piecewise(0, x < a, (x - a)^2), x)"));
    assert!(!got.contains("a /= 0"), "{got}");
    assert!(!got.contains("x = a"), "{got}");
}

#[test]
fn a_point_where_the_function_is_undefined_has_no_derivative() {
    assert_values(
        "diff(piecewise(x, x < 0, ln(x)), x)",
        &[("-1", "1"), ("0", "nan")],
    );
}

#[test]
fn a_point_outside_every_case_adds_nothing() {
    assert_eq!(
        print_canonical(&answer("diff(piecewise(x^2, x > 0), x)")),
        "piecewise(2*x, x > 0)"
    );
}

#[test]
fn the_bounds_of_an_and_condition_or_a_chain_are_breakpoints() {
    for text in [
        "diff(piecewise(x^2, x > 0 and x < 1, 0), x)",
        "diff(piecewise(x^2, 0 < x < 1, 0), x)",
    ] {
        assert_values(text, &[("0", "0"), ("1/2", "1"), ("1", "nan"), ("2", "0")]);
    }
}
