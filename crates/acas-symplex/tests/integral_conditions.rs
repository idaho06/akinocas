//! Definite integrals whose value holds under a condition on a parameter: the answer is
//! `piecewise`, with the integral itself for the other case.

mod common;
use common::*;

use acas_engine::{EngineOp, EvalSettings, SimplifyOptions};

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
