//! Definite integrals over an unbounded or singular interval: an integral symplex proves
//! divergent is `inf` or `-inf` when the integrand's sign is provable on bounds that do not
//! cross 0, and an integrand written as a quotient reaches the engine in its power form.

mod common;
use common::*;

use acas_engine::{Assumption, EngineOp, EngineOutput, EvalSettings, SimplifyOptions};
use acas_expr::print_canonical;

fn simplify_op(text: &str) -> EngineOp {
    EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }
}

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
    match run(simplify_op(text), settings(assumptions)) {
        Ok(output) => output,
        other => panic!("{text}: {other:?}"),
    }
}

/// The canonical text of the one result of Simplify on `text` with `assumptions` declared.
fn answer_with(text: &str, assumptions: &[&str]) -> String {
    let output = output(text, assumptions);
    assert_eq!(output.results.len(), 1, "{text}: {output:?}");
    assert_eq!(output.warning, None, "{text}: {output:?}");
    print_canonical(&output.results[0])
}

fn answer(text: &str) -> String {
    answer_with(text, &[])
}

// ---------------------------------------------------------------- the quotient shape

#[test]
fn a_quotient_with_a_parametric_power_integrates_like_the_power_form() {
    let declared = ["t > 0"];
    let quotient = answer_with("int(1/x^(t + 1), x)", &declared);
    assert!(!quotient.contains("int("), "{quotient}");
    assert_eq!(quotient, answer_with("int(x^(-t - 1), x)", &declared));
    assert_eq!(answer_with("int(1/x^(t + 1), x, 1, inf)", &declared), "1/t");
}

#[test]
fn a_power_whose_convergence_depends_on_its_exponent_stays_an_echo() {
    assert_eq!(
        answer_with("int(1/x^t, x, 1, inf)", &["t > 0"]),
        "int(1/x^t, x, 1, inf)"
    );
}

// ---------------------------------------------------------------- divergence

#[test]
fn a_divergent_integral_of_a_positive_integrand_is_inf() {
    for text in [
        "int(1/x, x, 1, inf)",
        "int(1/x, x, 0, 1)",
        "int(1/x^2, x, 0, 1)",
        "int(1/sqrt(x), x, 1, inf)",
        "int(x, x, 0, inf)",
    ] {
        assert_eq!(answer(text), "inf", "{text}");
    }
}

#[test]
fn a_divergent_integral_of_a_negative_integrand_is_minus_inf() {
    assert_eq!(answer("int(1/x, x, -inf, -1)"), "-inf");
    assert_eq!(answer("int(-1/x, x, 1, inf)"), "-inf");
}

#[test]
fn the_sign_of_a_parameter_decides_the_infinity() {
    assert_eq!(answer_with("int(c/x, x, 1, inf)", &["c > 0"]), "inf");
    assert_eq!(answer_with("int(c/x, x, 1, inf)", &["c < 0"]), "-inf");
    let undeclared = output("int(c/x, x, 1, inf)", &[]);
    assert_eq!(
        print_canonical(&undeclared.results[0]),
        "int(c/x, x, 1, inf)"
    );
}

#[test]
fn a_divergence_whose_sign_is_not_provable_stays_an_echo() {
    // Infinities of both signs: the integral stays, with the point named.
    let pole = output("int(1/x, x, -1, 1)", &[]);
    assert_eq!(print_canonical(&pole.results[0]), "int(1/x, x, -1, 1)");
    assert_eq!(
        pole.warning.as_deref(),
        Some("the integral diverges at x = 0 (inf - inf)")
    );
    for text in [
        "int(x, x, -inf, inf)",
        "int(sin(x), x, 0, inf)",
        "int(x^n, x, 1, inf)",
    ] {
        let result = print_canonical(&output(text, &[]).results[0]);
        assert!(result.starts_with("int("), "{text}: {result}");
    }
}

#[test]
fn a_convergent_integral_is_unchanged() {
    assert_eq!(answer("int(1/x^2, x, 1, inf)"), "1");
    assert_eq!(answer("int(e^(-x), x, 0, inf)"), "1");
    assert_eq!(answer("int(ln(x), x, 0, 1)"), "-1");
    assert_eq!(answer("int(1/sqrt(x), x, 0, 1)"), "2");
}
