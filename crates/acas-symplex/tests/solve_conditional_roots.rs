//! Solve of an equation whose roots hold for some values of its other letters only: each root
//! carries its condition as a `piecewise`, a root that always holds stays plain, and an equation
//! whose conditions cannot be read is shown back with the advice to declare signs.

mod common;
use common::*;

use acas_engine::{AngleUnit, Domain, EngineOp, EvalSettings, SimplifyOptions};
use acas_expr::{Name, print_canonical};

const UNSOLVED: &str =
    "could not solve this; it is shown unsolved, which does not mean there are no solutions";

fn solve_in(settings: EvalSettings, text: &str, unknown: &str) -> (Vec<String>, Option<String>) {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vec![Name::new(unknown)],
    };
    let (results, _, warning) = answer(op, settings);
    (results, warning)
}

fn solve(assumptions: &[&str], text: &str, unknown: &str) -> (Vec<String>, Option<String>) {
    solve_in(
        declared(EvalSettings::default(), assumptions),
        text,
        unknown,
    )
}

#[track_caller]
fn assert_roots(assumptions: &[&str], text: &str, unknown: &str, expected: &[&str]) {
    let (results, warning) = solve(assumptions, text, unknown);
    assert_eq!(results, expected, "{text} for {unknown}");
    assert_eq!(warning, None, "{text} for {unknown}");
}

#[test]
fn a_root_of_a_radical_equation_carries_its_condition() {
    for (text, unknown, root) in [
        ("sqrt(x) = a", "x", "x = piecewise(a^2, a >= 0)"),
        ("sqrt(x+a) = b", "x", "x = piecewise(b^2 - a, b >= 0)"),
        ("x^(1/3) = a", "x", "x = piecewise(a^3, a >= 0)"),
        ("x^(2/3) = a", "x", "x = piecewise(a^(3/2), a >= 0)"),
    ] {
        assert_roots(&[], text, unknown, &[root]);
    }
}

#[test]
fn a_formula_is_solved_for_a_letter_under_a_root() {
    for (text, unknown, root) in [
        (
            "T = 2*pi*sqrt(L/g)",
            "L",
            "L = piecewise(T^2*g/(4*pi^2), T >= 0)",
        ),
        (
            "T = 2*pi*sqrt(L/g)",
            "g",
            "g = piecewise(4*pi^2*L/T^2, T >= 0)",
        ),
        ("v = sqrt(2*g*h)", "h", "h = piecewise(v^2/(2*g), v >= 0)"),
        ("v = sqrt(2*g*h)", "g", "g = piecewise(v^2/(2*h), v >= 0)"),
    ] {
        let (results, _) = solve(&[], text, unknown);
        assert_eq!(results, [root], "{text} for {unknown}");
    }
}

#[test]
fn every_root_carries_the_condition_it_needs() {
    assert_roots(
        &[],
        "sqrt(a^2 + x^2) = c",
        "x",
        &[
            "x = piecewise(sqrt(c^2 - a^2), c >= 0)",
            "x = piecewise(-sqrt(c^2 - a^2), c >= 0)",
        ],
    );
    assert_roots(
        &[],
        "abs(x - a) = b",
        "x",
        &[
            "x = piecewise(a + b, b >= 0)",
            "x = piecewise(a - b, b >= 0)",
        ],
    );
}

#[test]
fn a_root_that_always_holds_stays_plain_next_to_a_conditional_one() {
    let (mut results, _) = solve(&[], "ln(a*x) + ln(x) = 1", "x");
    results.sort();
    assert_eq!(
        results,
        ["x = piecewise(-sqrt(e/a), a < 0)", "x = sqrt(e/a)"]
    );
}

#[test]
fn a_condition_with_two_ends_joins_them() {
    assert_roots(
        &[],
        "atan(x) = a",
        "x",
        &["x = piecewise(tan(a), a > -(pi/2) and a < pi/2)"],
    );
}

#[test]
fn a_declaration_that_settles_the_condition_gives_the_plain_root() {
    assert_roots(&["a > 0"], "sqrt(x) = a", "x", &["x = a^2"]);
    assert_roots(
        &["b >= 0"],
        "abs(x - a) = b",
        "x",
        &["x = a + b", "x = a - b"],
    );
}

#[test]
fn the_declared_range_of_the_unknown_still_applies() {
    let (results, _) = solve(&["x > 0"], "abs(x) = a", "x");
    assert_eq!(
        results.first().map(String::as_str),
        Some("x = piecewise(a, a >= 0)")
    );
}

#[test]
fn an_equation_symplex_cannot_solve_is_shown_back() {
    for text in ["x^x = c", "cos(x) = x", "abs(x) = -x", "x^5 + a*x + 1 = 0"] {
        let (results, warning) = solve(&[], text, "x");
        assert_eq!(results.len(), 1, "{text}: {results:?}");
        assert!(!results[0].contains("piecewise"), "{text}: {results:?}");
        assert_eq!(warning.as_deref(), Some(UNSOLVED), "{text}");
    }
}

#[test]
fn a_condition_that_cannot_be_read_asks_for_the_signs() {
    let (results, warning) = solve(&[], "ln(x) + ln(x+a) = ln(b)", "x");
    assert_eq!(results.len(), 1);
    assert_eq!(
        warning.as_deref(),
        Some(
            "the solutions depend on the values of a, b; declaring their signs, such as a > 0, \
             may solve this"
        )
    );
    assert_roots(
        &["a > 0", "b > 0"],
        "ln(x) + ln(x+a) = ln(b)",
        "x",
        &["x = sqrt(a^2 + 4*b)/2 - a/2"],
    );
}

#[test]
fn an_equation_solved_only_with_declared_signs_asks_for_them() {
    for (text, names) in [
        ("x*ln(x) = a", "a"),
        ("p*x = -ln(x)", "p"),
        ("p*x = -log(x, 10)", "p"),
    ] {
        let (results, warning) = solve(&[], text, "x");
        assert_eq!(results.len(), 1, "{text}: {results:?}");
        assert_eq!(
            warning,
            Some(format!(
                "the solutions depend on the values of {names}; declaring their signs, such as \
                 {names} > 0, may solve this"
            )),
            "{text}"
        );
    }
    assert_roots(&["a > 0"], "x*ln(x) = a", "x", &["x = e^LambertW(a)"]);
    assert_roots(&["p > 0"], "p*x = -ln(x)", "x", &["x = LambertW(p)/p"]);
}

#[test]
fn a_declared_range_is_not_contradicted_by_the_advice() {
    let (_, open) = solve(&[], "sqrt(x) + x = a", "x");
    assert!(open.is_some_and(|warning| warning.contains("a > 0")));
    for range in ["a < -1", "a <= 0", "a < 0"] {
        let (_, warning) = solve(&[range], "sqrt(x) + x = a", "x");
        assert!(
            !warning.as_deref().unwrap_or_default().contains("a > 0"),
            "{range}: {warning:?}"
        );
    }
}

#[test]
fn over_the_complex_numbers_the_condition_cannot_be_read() {
    let settings = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    let (results, warning) = solve_in(settings, "sqrt(x) = a", "x");
    assert_eq!(results.len(), 1);
    assert_eq!(
        warning.as_deref(),
        Some(
            "the solutions depend on the values of a; declaring their signs, such as a > 0, \
             may solve this"
        )
    );
}

#[test]
fn in_degrees_the_condition_is_in_degrees() {
    let settings = EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    };
    let (results, _) = solve_in(settings, "asin(x) = a", "x");
    assert_eq!(results, ["x = piecewise(sin(a), a >= -90 and a <= 90)"]);
}

#[test]
fn general_solve_and_a_solve_call_give_the_same_roots() {
    let general = EngineOp::SolveGeneral {
        expr: typed("sqrt(x) = a"),
        var: Some(Name::new("x")),
        interval: None,
    };
    assert_eq!(
        canonical_one(run_default(general)),
        "x = piecewise(a^2, a >= 0)"
    );
    let call = EngineOp::Simplify {
        expr: typed("solve(sqrt(x) = a, x)"),
        options: SimplifyOptions::default(),
    };
    assert_eq!(
        canonical_one(run_default(call)),
        "[x = piecewise(a^2, a >= 0)]"
    );
}

#[test]
fn a_conditional_root_simplifies_to_itself() {
    let op = EngineOp::Solve {
        expr: typed("sqrt(x+a) = b"),
        vars: vec![Name::new("x")],
    };
    let results = run_default(op).expect("solve").results;
    let text = print_canonical(&results[0]);
    let again = EngineOp::Simplify {
        expr: typed(&text),
        options: SimplifyOptions::default(),
    };
    assert_eq!(canonical_one(run_default(again)), text);
}
