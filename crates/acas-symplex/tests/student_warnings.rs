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
        warning.unwrap_or_default()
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
fn a_pole_inside_the_interval_is_named() {
    for (text, point) in [
        ("int(1/x^2, x, -1, 1)", "0"),
        ("int(1/x, x, -1, 1)", "0"),
        ("int(1/(x-1)^2, x, 0, 3)", "1"),
        ("int(tan(x), x, 0, pi)", "pi/2"),
        ("int(tan(x), x, 0, 10)", "pi/2"),
    ] {
        assert_warns(simplify(text), &format!("{POLE}{point}"));
        assert_warns(simplify(text), "inside the interval");
        assert_silent(simplify(text), "divergent");
    }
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
