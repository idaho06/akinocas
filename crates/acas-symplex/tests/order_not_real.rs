//! Order relations with a side that is not real: false in `check`, without solutions in `solve`.
//! Where a side is real only for some values, `check` is true only when the declarations prove it
//! real throughout. `=` and `/=` behave as between reals.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EngineOutput, EvalSettings};
use acas_expr::{Expr, print_canonical};

fn run_in(assumptions: &[&str], op: impl Fn(Expr) -> EngineOp, text: &str) -> EngineOutput {
    let settings = EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    run(op(typed(text)), settings).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn check(assumptions: &[&str], text: &str) -> String {
    print_canonical(&run_in(assumptions, EngineOp::Check, text).results[0])
}

fn solve(assumptions: &[&str], text: &str) -> String {
    let op = |expr| EngineOp::Solve {
        expr,
        vars: Vec::new(),
    };
    let out = run_in(assumptions, op, text);
    let results: Vec<String> = out.results.iter().map(print_canonical).collect();
    if results.is_empty() {
        assert_eq!(out.note.as_deref(), Some("No solutions found"), "{text}");
        return "(none)".to_owned();
    }
    results.join(" ; ")
}

#[test]
fn an_order_with_a_side_that_is_not_real_is_false() {
    let mut failures = Vec::new();
    for (assumption, input) in [
        ("x > 0", "x + i > i"),
        ("x > 0", "x + i >= i"),
        ("p > 0", "sqrt(-p) + 1 > sqrt(-p)"),
        ("x > 0", "x + acos(2) > acos(2)"),
        ("x > 0", "x^2 + 1 + i > i"),
        ("x < 0", "sqrt(x) + 1 > sqrt(x)"),
        ("x < 0", "ln(x) + 1 > ln(x)"),
    ] {
        let got = check(&[assumption], input);
        if got != "false" {
            failures.push(format!("{assumption} | {input}: {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The verdict of Check with its note, or the verdict alone when there is none.
fn check_note(assumptions: &[&str], text: &str) -> String {
    let out = run_in(assumptions, EngineOp::Check, text);
    match out.note {
        Some(note) => note.to_string(),
        None => print_canonical(&out.results[0]),
    }
}

#[track_caller]
fn assert_checks(cases: &[(&[&str], &str)], expected: &str) {
    let mut failures = Vec::new();
    for (assumptions, input) in cases {
        let got = check_note(assumptions, input);
        if got != expected {
            failures.push(format!("{assumptions:?} | {input}: {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_order_whose_sides_are_real_throughout_is_true() {
    assert_checks(
        &[
            (&[], "x + 1 > x"),
            (&[], "x^(1/3) + 1 > x^(1/3)"),
            (&[], "sqrt(x^4 + x^2 + 1) + 1 > sqrt(x^4 + x^2 + 1)"),
            (&[], "sqrt(x^2 - 2x + 2) + 1 > sqrt(x^2 - 2x + 2)"),
            (&[], "sqrt(2 + sin(x)) + 1 > sqrt(2 + sin(x))"),
            (&[], "ln(x^2 + 1) + 1 > ln(x^2 + 1)"),
            (&[], "1/(1 + exp(x)) > 0"),
            (&["x > 0"], "sqrt(x) + 1 > sqrt(x)"),
            (&["x >= 0"], "sqrt(x) + 1 > sqrt(x)"),
            (&["x > 0"], "ln(x) + 1 > ln(x)"),
            (&["x < 0"], "1/x + 1 > 1/x"),
            (&["x > 0", "y > 0"], "sqrt(x*y) + 1 > sqrt(x*y)"),
            (&["n integer"], "1/(2n + 1) + 1 > 1/(2n + 1)"),
        ],
        "true",
    );
}

#[test]
fn an_order_with_a_side_real_only_for_some_values_names_them() {
    for (assumptions, input, expected) in [
        (&[][..], "sqrt(x) + 1 > sqrt(x)", "x >= 0"),
        (&[], "sqrt(x) >= sqrt(x)", "x >= 0"),
        (&[], "ln(x) + 1 > ln(x)", "x > 0"),
        (&["x >= 0"], "ln(x) + 1 > ln(x)", "x > 0"),
        (&["x > 1"], "sqrt(x - 2) + 1 > sqrt(x - 2)", "x >= 2"),
        (&[], "asin(x) + 1 > asin(x)", "-1 <= x <= 1"),
        (&[], "acosh(x) + 1 > acosh(x)", "x >= 1"),
        (&[], "sqrt(x) + a + 1 > sqrt(x) + a", "x >= 0"),
        (
            &[],
            "sqrt(x^2 - 1) + 1 > sqrt(x^2 - 1)",
            "x <= -1 or x >= 1",
        ),
        (
            &[],
            "sqrt(x) + 1/(x - 1) + 1 > sqrt(x) + 1/(x - 1)",
            "0 <= x < 1 or x > 1",
        ),
    ] {
        assert_eq!(
            check_note(assumptions, input),
            format!("depends on x: true where {expected}"),
            "{assumptions:?} | {input}"
        );
    }
}

/// With several variables the values are not listed.
#[test]
fn an_order_real_for_some_values_of_two_variables_depends_on_them() {
    assert_checks(
        &[(&[], "1/(sqrt(x) - sqrt(y)) >= (sqrt(x) + sqrt(y))/(x - y)")],
        "depends on x",
    );
    assert_checks(&[(&[], "sqrt(x*y) + 1 > sqrt(x*y)")], "could not decide");
}

#[test]
fn an_order_that_is_real_nowhere_is_false() {
    assert_checks(
        &[(&[], "sqrt(x) + sqrt(-x - 1) + 1 > sqrt(x) + sqrt(-x - 1)")],
        "false",
    );
}

#[test]
fn the_parts_of_a_joined_condition_can_cover_each_other() {
    assert_eq!(check(&[], "sqrt(x) + 1 > sqrt(x) or x < 0"), "true");
}

#[test]
fn an_equality_does_not_ask_for_real_sides() {
    assert_eq!(check(&[], "sqrt(x)^2 = x"), "true");
    assert_eq!(check(&[], "sqrt(x) + 1 /= sqrt(x)"), "true");
}

#[test]
fn not_equal_holds_between_values_that_are_not_real() {
    assert_eq!(check(&["x > 0"], "x + i /= i"), "true");
}

#[test]
fn an_order_with_a_side_that_is_not_real_has_no_solutions() {
    let mut failures = Vec::new();
    for (assumptions, input, expected) in [
        (&[][..], "x + i > i", "(none)"),
        (&[], "t + acos(2) > 2t + acos(2)", "(none)"),
        (&[], "[x + i > i, x < 3]", "(none)"),
        (&[], "x + i > i or x < -1", "x < -1"),
    ] {
        let got = solve(assumptions, input);
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_declared_sign_proves_a_side_unreal_in_solve() {
    let op = |expr| EngineOp::Solve {
        expr,
        vars: vec![acas_expr::Name::new("x")],
    };
    let out = run_in(&["a > 0"], op, "x + sqrt(-a) > sqrt(-a)");
    assert!(out.results.is_empty(), "{:?}", out.results);
}

#[test]
fn a_chain_with_a_side_that_is_not_real_has_no_solutions() {
    assert_eq!(solve(&[], "i < x + i < 3 + i"), "(none)");
    assert_eq!(solve(&[], "[i < x + i < 3 + i, x < 2]"), "(none)");
    assert_eq!(solve(&[], "i < x + i < 3 + i or x < -1"), "x < -1");
}

#[test]
fn a_region_with_a_side_that_is_not_real_is_empty() {
    let op = |expr| EngineOp::Solve {
        expr,
        vars: Vec::new(),
    };
    let out = run_in(&[], op, "[x + i > i, y > 0]");
    assert!(out.results.is_empty(), "{:?}", out.results);
}

#[test]
fn an_optimum_under_a_constraint_that_is_not_real_does_not_exist() {
    let op = |expr| EngineOp::Simplify {
        expr,
        options: acas_engine::SimplifyOptions::default(),
    };
    let out = run_in(&[], op, "maximize(x, [x + i > i, x < 3])");
    assert_eq!(print_canonical(&out.results[0]), "[]");
}
