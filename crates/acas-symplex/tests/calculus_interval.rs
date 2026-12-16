//! A parameter declared on an interval of exact bounds (`b > 1`, `b >= 1/2`, `b < 5`). The
//! engine gets the sign class the bounds imply, everywhere: `abs(b)` is `b` with `b > 1`.
//! An integral that stays unevaluated is retried once with the parameter shifted by one of its
//! ends — the lower end when it is finite and not 0, else the upper end: `b = L + β` with `β`
//! positive for an open end and non-negative for a closed one, `b = U - β` for the upper end —
//! and its answer is unshifted; an answer that still holds a calculus node is dropped, so the
//! integral echoes.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EngineOutput, EvalSettings, SimplifyOptions};
use acas_expr::print_canonical;

fn settings(assumptions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    }
}

/// The successful output of Simplify on `text` with `assumptions` declared.
fn output(text: &str, assumptions: &[&str]) -> EngineOutput {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    match run(op, settings(assumptions)) {
        Ok(output) => output,
        other => panic!("{text}: {other:?}"),
    }
}

/// The canonical text of the one result of Simplify on `text` with `assumptions` declared; no
/// row of this file carries a warning.
fn answer(text: &str, assumptions: &[&str]) -> String {
    let output = output(text, assumptions);
    assert_eq!(output.results.len(), 1, "{text}: {output:?}");
    assert_eq!(output.warning, None, "{text}: {output:?}");
    print_canonical(&output.results[0])
}

/// Asserts that Simplify of `text` is a closed form equal to `expected` under `assumptions`:
/// symplex spells a quotient its own way (`-1/(1 - b)` for `1/(b - 1)`), so the difference must
/// simplify to 0.
fn assert_equal_to(text: &str, assumptions: &[&str], expected: &str) {
    let got = answer(text, assumptions);
    assert!(!got.contains("int("), "{text}: {got}");
    assert_eq!(
        answer(&format!("({got}) - ({expected})"), assumptions),
        "0",
        "{text} with {assumptions:?}: {got}"
    );
}

// ---------------------------------------------------------------- the sign class

#[test]
fn a_bound_gives_the_engine_its_sign_class() {
    assert_eq!(answer("abs(b)", &["b > 1"]), "b");
    assert_eq!(answer("abs(b)", &["b >= 1/2"]), "b");
    assert_eq!(answer("abs(b)", &["b < -1"]), "-b");
    assert_eq!(answer("abs(b)", &["b <= -3/2"]), "-b");
    assert_eq!(answer("sqrt(b^2)", &["b > 2"]), "b");
    // Both ends: the lower end decides here.
    assert_eq!(answer("abs(b)", &["b > 1", "b < 3"]), "b");
    assert_eq!(answer("abs(b)", &["b > -3", "b < -1"]), "-b");
}

#[test]
fn a_bound_that_implies_no_sign_gives_none() {
    assert_eq!(answer("abs(b)", &["b > -1"]), "abs(b)");
    assert_eq!(answer("abs(b)", &["b < 5"]), "abs(b)");
    assert_eq!(answer("abs(b)", &["b >= -2", "b <= 2"]), "abs(b)");
}

#[test]
fn a_declaration_of_another_name_does_not_leak() {
    assert_eq!(answer("abs(c)", &["b > 1"]), "abs(c)");
    assert_eq!(
        answer("int(1/x^c, x, 1, inf)", &["b > 1"]),
        "int(1/x^c, x, 1, inf)"
    );
}

// ---------------------------------------------------------------- the shifted retry

#[test]
fn a_lower_bound_above_a_pole_makes_the_tail_integral_converge() {
    assert_eq!(answer("int(1/x^b, x, 1, inf)", &["b > 1"]), "1/(b - 1)");
    assert_equal_to("int(1/x^b, x, 1, inf)", &["b >= 2"], "1/(b - 1)");
    assert_equal_to("int(1/x^b, x, 1, inf)", &["b > 3/2"], "1/(b - 1)");
}

#[test]
fn a_lower_bound_below_zero_makes_the_unit_integral_converge() {
    assert_eq!(answer("int(x^b, x, 0, 1)", &["b > -1"]), "1/(b + 1)");
}

#[test]
fn an_upper_bound_shifts_down() {
    assert_equal_to("int(x^b, x, 1, inf)", &["b < -1"], "-1/(b + 1)");
    assert_equal_to("int(x^b, x, 1, inf)", &["b <= -2"], "-1/(b + 1)");
}

#[test]
fn a_two_sided_interval_shifts_by_its_lower_end_when_it_can() {
    assert_eq!(
        answer("int(1/x^b, x, 1, inf)", &["b > 1", "b < 3"]),
        "1/(b - 1)"
    );
}

#[test]
fn a_closed_end_that_admits_the_divergent_point_stays_an_echo() {
    // `b = 1` is allowed, and ∫₁^∞ 1/x diverges.
    assert_eq!(
        answer("int(1/x^b, x, 1, inf)", &["b >= 1"]),
        "int(1/x^b, x, 1, inf)"
    );
    assert_eq!(
        answer("int(x^b, x, 0, 1)", &["b >= -1"]),
        "int(x^b, x, 0, 1)"
    );
}

#[test]
fn a_sign_class_alone_is_not_enough_and_stays_an_echo() {
    assert_eq!(
        answer("int(1/x^b, x, 1, inf)", &["b > 0"]),
        "int(1/x^b, x, 1, inf)"
    );
    assert_eq!(
        answer("int(1/x^b, x, 1, inf)", &["b > 1/2"]),
        "int(1/x^b, x, 1, inf)"
    );
    assert_eq!(
        answer("int(1/x^b, x, 1, inf)", &[]),
        "int(1/x^b, x, 1, inf)"
    );
}

#[test]
fn a_two_sided_interval_shifts_by_its_upper_end_when_the_lower_is_zero() {
    // `b = 1 - β` with `β` positive: ∫₀¹ x^(β - 1) is 1/β.
    assert_eq!(
        answer("int(1/x^b, x, 0, 1)", &["b > 0", "b < 1"]),
        "1/(1 - b)"
    );
    assert_eq!(
        answer("int(1/x^b, x, 0, 1)", &["b >= 0", "b < 1"]),
        "1/(1 - b)"
    );
}

#[test]
fn a_closed_upper_end_that_admits_the_divergent_point_stays_an_echo() {
    assert_eq!(
        answer("int(1/x^b, x, 0, 1)", &["b > 0", "b <= 1"]),
        "int(1/x^b, x, 0, 1)"
    );
}

#[test]
fn a_parameter_that_is_not_in_the_integrand_is_not_shifted() {
    assert_eq!(answer("int(1/x^2, x, 1, inf)", &["c > 1"]), "1");
    assert_eq!(
        answer("int(1/x^c, x, 1, inf)", &["b > 1"]),
        "int(1/x^c, x, 1, inf)"
    );
}

#[test]
fn an_integral_symplex_answers_without_the_shift_is_unchanged() {
    assert_eq!(answer("int(1/x^2, x, 1, inf)", &["b > 1"]), "1");
    assert_eq!(answer("int(e^(-x), x, 0, inf)", &["b > 1"]), "1");
    assert_eq!(answer("int(x^2, x, 0, 3)", &["b > 1"]), "9");
}
