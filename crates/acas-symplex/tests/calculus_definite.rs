//! A definite integral with a symbolic bound or parameter that the engine refuses (it cannot
//! decide where the integrand is singular) is answered as the antiderivative at the bounds,
//! `F(hi) - F(lo)`, with a warning. Answers are checked by substituting numbers and comparing
//! with the numeric integral, so the checks do not depend on how the generic case is spelled.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EngineOutput, EvalSettings, SimplifyOptions};
use acas_expr::{Expr, Head, print_canonical, substitute};

/// The successful output of Simplify on `text`.
fn simplify_output(text: &str) -> EngineOutput {
    match run_default(simplify_op(text)) {
        Ok(output) => output,
        other => panic!("{text}: {other:?}"),
    }
}

fn simplify_op(text: &str) -> EngineOp {
    EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }
}

/// The one result of Simplify on `text`.
fn answer(text: &str) -> Expr {
    let mut output = simplify_output(text);
    assert_eq!(output.results.len(), 1, "{text}: {output:?}");
    output.results.remove(0)
}

fn canonical(text: &str) -> String {
    print_canonical(&answer(text))
}

/// The warning of Simplify on `text`.
fn warning(text: &str) -> Option<String> {
    simplify_output(text).warning.map(String::from)
}

/// `answer` with each `name = value` substituted and simplified, as canonical text.
fn at(text: &str, values: &[(&str, &str)]) -> String {
    let pairs: Vec<(Expr, Expr)> = values.iter().map(|(n, v)| (typed(n), typed(v))).collect();
    let expr = substitute(&answer(text), &pairs);
    let output = match run_default(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    }) {
        Ok(output) => output,
        other => panic!("{text}: {other:?}"),
    };
    print_canonical(&output.results[0])
}

/// The numeric value of `expr`, approximated.
fn number(expr: Expr) -> f64 {
    let output = match run_default(EngineOp::Approximate { expr, digits: 12 }) {
        Ok(output) => output,
        other => panic!("{other:?}"),
    };
    let text = print_canonical(&output.results[0]);
    text.parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"))
}

/// The answer of the integral `text` at `values`, as a number, and the numeric integral at the
/// same values: the two agree.
fn assert_agrees(text: &str, values: &[(&str, &str)]) {
    let pairs: Vec<(Expr, Expr)> = values.iter().map(|(n, v)| (typed(n), typed(v))).collect();
    let closed = number(simplify_expr(substitute(&answer(text), &pairs)));
    let numeric = number(substitute(&typed(text), &pairs));
    assert!(
        (closed - numeric).abs() < 1e-8 * numeric.abs().max(1.0),
        "{text} at {values:?}: {closed} against {numeric}"
    );
}

fn simplify_expr(expr: Expr) -> Expr {
    match run_default(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    }) {
        Ok(mut output) => output.results.remove(0),
        other => panic!("{other:?}"),
    }
}

fn is_piecewise(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Fn(name), _) if name.as_str() == "piecewise")
}

/// A fallback answer carries the warning that names the fallback and hints `declare`.
fn assert_warned(text: &str) {
    let warning = warning(text).unwrap_or_else(|| panic!("{text}: no warning"));
    assert!(warning.contains("F(b) - F(a)"), "{warning}");
    assert!(warning.contains("declare"), "{warning}");
}

// ---------------------------------------------------------------- the fallback answers

#[test]
fn the_power_integral_between_symbolic_bounds_keeps_its_case_split() {
    let text = "int(x^n, x, a, b)";
    assert_eq!(
        canonical(text),
        "piecewise(b^(n + 1)/(n + 1) - a^(n + 1)/(n + 1), n /= -1, ln(abs(b)) - ln(abs(a)))"
    );
    assert_eq!(at(text, &[("n", "2"), ("a", "1"), ("b", "2")]), "7/3");
    assert_eq!(at(text, &[("n", "-1"), ("a", "1"), ("b", "2")]), "ln(2)");
    assert_agrees(text, &[("n", "2"), ("a", "1"), ("b", "3")]);
    assert_agrees(text, &[("n", "-3/2"), ("a", "1"), ("b", "4")]);
    assert_warned(text);
}

#[test]
fn a_bound_of_one_cancels_the_anchoring_constant() {
    assert_eq!(
        canonical("int(x^n, x, 1, b)"),
        "piecewise(b^(n + 1)/(n + 1) - 1/(n + 1), n /= -1, ln(abs(b)))"
    );
    assert_eq!(at("int(x^n, x, 1, b)", &[("n", "2"), ("b", "2")]), "7/3");
    assert_eq!(at("int(x^n, x, a, 1)", &[("n", "2"), ("a", "2")]), "-7/3");
    assert_agrees("int(x^n, x, 1, b)", &[("n", "3"), ("b", "2")]);
    assert_agrees("int(x^n, x, a, 1)", &[("n", "3"), ("a", "2")]);
    assert_warned("int(x^n, x, 1, b)");
}

#[test]
fn an_exponent_that_is_also_a_bound_is_a_power_integral() {
    let text = "int(x^a, x, a, b)";
    assert!(is_piecewise(&answer(text)), "{}", canonical(text));
    assert_eq!(at(text, &[("a", "1"), ("b", "2")]), "3/2");
    assert_warned(text);
}

#[test]
fn a_constant_factor_stays_outside_the_case_split() {
    let text = "int(c*x^n, x, 1, b)";
    assert_agrees(text, &[("c", "3"), ("n", "2"), ("b", "2")]);
    assert_agrees(text, &[("c", "3"), ("n", "-1"), ("b", "2")]);
    assert_warned(text);
}

#[test]
fn the_reciprocal_integral_is_a_difference_of_logarithms() {
    assert_eq!(canonical("int(1/x, x, a, b)"), "ln(abs(b)) - ln(abs(a))");
    assert_eq!(canonical("int(1/x, x, 1, b)"), "ln(abs(b))");
    assert_eq!(at("int(1/x, x, 1, b)", &[("b", "-2")]), "ln(2)");
    assert_agrees("int(1/x, x, a, b)", &[("a", "1"), ("b", "5")]);
    assert_warned("int(1/x, x, a, b)");
}

#[test]
fn the_logarithmic_family_between_symbolic_bounds() {
    assert_agrees("int(x^n*ln(x), x, 1, b)", &[("n", "2"), ("b", "3")]);
    assert_agrees("int(x^n*ln(x), x, 1, b)", &[("n", "-1"), ("b", "3")]);
    assert_warned("int(x^n*ln(x), x, 1, b)");
}

#[test]
fn the_linear_denominator_and_the_shifted_power() {
    assert_agrees(
        "int(1/(a*x+b), x, c, d)",
        &[("a", "2"), ("b", "1"), ("c", "0"), ("d", "3")],
    );
    assert_agrees(
        "int(1/(a*x+b), x, c, d)",
        &[("a", "0"), ("b", "2"), ("c", "0"), ("d", "3")],
    );
    assert_agrees(
        "int((a*x+b)^n, x, c, d)",
        &[("a", "2"), ("b", "1"), ("n", "3"), ("c", "0"), ("d", "1")],
    );
    assert_warned("int(1/(a*x+b), x, c, d)");
}

#[test]
fn the_rational_integral_with_a_parameter() {
    assert_agrees(
        "int(1/(x^2+k), x, a, b)",
        &[("k", "4"), ("a", "1"), ("b", "3")],
    );
    assert_warned("int(1/(x^2+k), x, a, b)");
}

// ---------------------------------------------------------------- the guards: echo

#[test]
fn a_bound_at_a_pole_or_at_infinity_stays_unevaluated() {
    for text in [
        "int(x^n, x, 0, b)",
        "int(x^n, x, 0, 1)",
        "int(x^n, x, 1, inf)",
    ] {
        let output = simplify_output(text);
        assert_eq!(
            print_canonical(&output.results[0]),
            print_canonical(&typed(text)),
            "{text}"
        );
        assert_eq!(output.warning, None, "{text}");
    }
}

#[test]
fn a_numeric_integral_keeps_the_engine_verdict() {
    // A proven divergence is never turned into a number by the fallback.
    let text = "int(x^(-2), x, -1, 1)";
    assert_eq!(canonical(text), "inf");
    assert_eq!(warning(text), None);
}

/// Asserts that `text` stays as typed, warned that it diverges at `points` unless its constant
/// factor is zero.
#[track_caller]
fn assert_diverges_with_a_factor(text: &str, points: &str) {
    let output = simplify_output(text);
    assert_eq!(
        print_canonical(&output.results[0]),
        print_canonical(&typed(text)),
        "{text}"
    );
    assert_eq!(
        output.warning,
        Some(format!(
            "the integral diverges at x = {points} for a nonzero constant factor"
        ))
        .map(Into::into),
        "{text}"
    );
}

#[test]
fn a_constant_factor_does_not_turn_a_divergent_integral_into_a_number() {
    for text in [
        "int(a/x^2, x, -1, 1)",
        "int(c/x^2, x, -1, 1)",
        "int(1/(a*x^2), x, -1, 1)",
        "int(a*b/x, x, -1, 1)",
    ] {
        assert_diverges_with_a_factor(text, "0");
    }
    assert_diverges_with_a_factor("int(a/x, x, 1, inf)", "inf");
}

#[test]
fn a_constant_factor_of_a_convergent_integral_is_answered() {
    assert_eq!(canonical("int(a/sqrt(abs(x)), x, -1, 1)"), "4*a");
    assert_eq!(warning("int(a/sqrt(abs(x)), x, -1, 1)"), None);
}

// ---------------------------------------------------------------- no fallback, no warning

#[test]
fn integrals_the_engine_answers_itself_carry_no_warning() {
    for text in [
        "int(e^(k*x), x, a, b)",
        "int(x^2, x, a, b)",
        "int(x^n, x, 1, 2)",
        "int(sin(k*x), x, 0, pi)",
        "x^2 + 1",
        "int(x^n, x)",
    ] {
        assert_eq!(warning(text), None, "{text}");
    }
    assert_eq!(canonical("int(x^2, x, a, b)"), "b^3/3 - a^3/3");
    assert!(is_piecewise(&answer("int(e^(k*x), x, a, b)")));
}

#[test]
fn declared_symbols_get_the_engines_own_answer() {
    let settings = EvalSettings {
        assumptions: ["a > 0", "b > 0", "n > 0"]
            .iter()
            .map(|s| Assumption::parse(s).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    let output = match run(simplify_op("int(x^n, x, a, b)"), settings) {
        Ok(output) => output,
        other => panic!("{other:?}"),
    };
    assert_eq!(output.warning, None, "{output:?}");
    assert!(!is_piecewise(&output.results[0]), "{output:?}");
    assert_eq!(
        print_canonical(&output.results[0]),
        "(b^(n + 1) - a^(n + 1))/(n + 1)"
    );
}

#[test]
fn a_fallback_inside_a_larger_expression_warns_once() {
    let output = simplify_output("int(1/x, x, a, b) + int(1/x, x, c, d)");
    let warning = output.warning.expect("a warning");
    assert_eq!(warning.matches("F(b) - F(a)").count(), 1, "{warning}");
}

#[test]
fn declared_signs_that_rule_out_a_zero_of_the_denominator_give_the_plain_answer() {
    let settings = declared(EvalSettings::default(), &["a > 0", "b > 0"]);
    let text = "int(1/(a*x + b*(1 - x))^2, x, 0, 1)";
    assert_eq!(canonical_one(run(simplify_op(text), settings)), "1/(a*b)");
}
