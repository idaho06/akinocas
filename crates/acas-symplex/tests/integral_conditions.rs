//! Definite integrals whose value holds under a condition on a parameter: the answer is
//! `piecewise`, with the integral itself for the other case.

mod common;
use common::*;

use acas_engine::{EngineOp, EvalSettings, SimplifyOptions};
use acas_expr::Name;

fn simplify_in(settings: EvalSettings, text: &str) -> (String, Option<String>) {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    let (results, _, warning) = answer(op, settings);
    assert_eq!(results.len(), 1, "{text}: {results:?}");
    (results[0].clone(), warning)
}

fn simplify(assumptions: &[&str], text: &str) -> (String, Option<String>) {
    simplify_in(declared(EvalSettings::default(), assumptions), text)
}

const CONDITIONAL: [(&str, &str); 3] = [
    (
        "int(1/(x^2+a^2), x, 0, 1)",
        "piecewise(atan(1/a)/a, a /= 0, int(1/(a^2 + x^2), x, 0, 1))",
    ),
    (
        "int(1/(x^2+a^2), x, 0, inf)",
        "piecewise(pi/(2*abs(a)), a /= 0, int(1/(a^2 + x^2), x, 0, inf))",
    ),
    (
        "int(1/(x^2+a^2)^(3/2), x, 0, 1)",
        "piecewise(1/(a^2*sqrt(a^2 + 1)), a /= 0, int(1/(a^2 + x^2)^(3/2), x, 0, 1))",
    ),
];

#[test]
fn a_value_that_needs_a_nonzero_parameter_carries_that_condition() {
    for (text, expected) in CONDITIONAL {
        assert_eq!(simplify(&[], text), (expected.to_owned(), None), "{text}");
    }
}

#[test]
fn a_conditional_integral_simplifies_to_itself() {
    for (_, text) in CONDITIONAL {
        assert_eq!(simplify(&[], text), (text.to_owned(), None), "{text}");
    }
}

#[test]
fn a_declaration_that_settles_the_condition_gives_the_plain_value() {
    let text = "int(1/(x^2+a^2), x, 0, 1)";
    assert_eq!(simplify(&["a > 0"], text), ("atan(1/a)/a".to_owned(), None));
}

#[test]
fn an_integral_without_a_conditional_value_stays() {
    let text = "int(1/(x + a), x, 0, 1)";
    let (answer, _) = simplify(&[], text);
    assert!(!answer.contains("piecewise"), "{answer}");
}

/// Integrals whose value the engine gives without a condition, although it holds `ln(abs(a))`.
const UNDEFINED_AT_ZERO: [(&str, &str); 2] = [
    (
        "int(sqrt(x^2+a^2), x, 0, 1)",
        "piecewise(-(a^2*ln(2*abs(a)))/2 + a^2*ln(2*sqrt(a^2 + 1) + 2)/2 + sqrt(a^2 + 1)/2, \
         a /= 0, int(sqrt(a^2 + x^2), x, 0, 1))",
    ),
    (
        "int(1/sqrt(x^2+a^2), x, 0, 1)",
        "piecewise(ln(2*sqrt(a^2 + 1) + 2) - ln(2*abs(a)), a /= 0, \
         int(1/sqrt(a^2 + x^2), x, 0, 1))",
    ),
];

#[test]
fn a_value_that_is_undefined_at_zero_says_so() {
    for (text, expected) in UNDEFINED_AT_ZERO {
        assert_eq!(simplify(&[], text), (expected.to_owned(), None), "{text}");
        assert_eq!(
            simplify(&[], expected),
            (expected.to_owned(), None),
            "{text}"
        );
    }
}

#[test]
fn a_value_defined_for_every_declared_parameter_stays_plain() {
    for (assumptions, text) in [
        (&["a > 0"][..], "int(sqrt(x^2+a^2), x, 0, 1)"),
        (&["a > 0"], "int(1/sqrt(x^2+a^2), x, 0, 1)"),
        (&["a > 0"], "int(1/sqrt(a^2-x^2), x, -a/2, a/2)"),
        (&["a > 0"], "int(sqrt(a^2-x^2), x, 0, a)"),
        (&[], "int(a*x, x, 0, 1)"),
        (&[], "int(x/sqrt(x^2+1), x, 0, 1)"),
    ] {
        let (answer, _) = simplify(assumptions, text);
        assert!(!answer.contains("piecewise"), "{text}: {answer}");
        assert!(!answer.starts_with("int("), "{text}: {answer}");
    }
}

#[test]
fn a_denominator_that_never_vanishes_adds_no_condition() {
    assert_eq!(
        simplify(&["n > 0"], "int(x^n*(1-x), x, 0, 1)"),
        ("1/((n + 1)*(n + 2))".to_owned(), None)
    );
}

#[test]
fn an_integral_inside_another_operation_adds_no_condition() {
    // The condition belongs to an answer. Inside a larger expression it would keep the outer
    // operation from working on the value.
    for text in [
        "int(int(sqrt(x^2+y^2), x, 0, 1), y, 0, 1)",
        "diff(int(sqrt(x^2+a^2), x, 0, 1), a)",
        "sum(int(sqrt(x^2+a^2), x, 0, 1), k, 1, 2)",
        "2*int(sqrt(x^2+a^2), x, 0, 1)",
        "int(x/(x^2+a^2), x, 0, 1) = 1",
        "[int(1/sqrt(c*x), x, 1, 4), 1]",
    ] {
        let (answer, _) = simplify(&[], text);
        assert!(!answer.contains("/= 0"), "{text}: {answer}");
    }
}

#[test]
fn an_integral_in_a_difference_cancels_against_its_value() {
    assert_eq!(
        simplify(&[], "int(1/sqrt(c*x), x, 1, 4) - 2/sqrt(c)"),
        ("0".to_owned(), None)
    );
}

#[test]
fn an_equation_with_an_integral_is_solved() {
    let text = "int(1/sqrt(c*x), x, 1, 4) = 1";
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: vec![Name::new("c")],
    };
    let (results, _, _) = answer(op, EvalSettings::default());
    assert_eq!(results, ["c = 4"], "{text}");
}

#[test]
fn a_check_of_an_integral_against_its_value_is_decided() {
    let text = "int(1/sqrt(c*x), x, 1, 4) = 2/sqrt(c)";
    let (results, note, _) = answer(EngineOp::Check(typed(text)), EvalSettings::default());
    assert_eq!(results, ["true"], "{text}");
    assert_eq!(note.as_deref(), Some("holds only where c /= 0"), "{text}");
}

#[test]
fn a_possible_pole_inside_the_interval_is_not_hidden_by_a_condition() {
    // With `a` between 0 and 1 the integrand has a pole in the interval.
    for text in [
        "int(1/(x^2 - a^2), x, 0, 1)",
        "int(1/(x^2 - a^2)^2, x, 0, 1)",
        "int(1/(a*x - 1)^2, x, 0, 1)",
        "int(1/(x - a)^2, x, 0, 1)",
    ] {
        let (answer, warning) = simplify(&[], text);
        assert!(
            answer.starts_with("int(") || warning.is_some(),
            "{text}: {answer}"
        );
    }
}
