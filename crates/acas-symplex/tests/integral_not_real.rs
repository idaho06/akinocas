//! Definite integrals over an interval where the integrand is not real: the value is complex,
//! and in the real domain a warning says why.

mod common;
use common::*;

use acas_engine::{Branch, Domain, EngineOp, EvalSettings, SimplifyOptions};

const NOT_REAL: &str = "the integrand is not real on part of the interval";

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

#[test]
fn a_value_that_leaves_the_reals_warns() {
    for (text, expected) in [
        (
            "int(sqrt(x^2-1), x, 0, 2)",
            "sqrt(3) - ln(sqrt(3) + 2)/2 + pi*i/4",
        ),
        ("int(sqrt(x^3), x, -1, 0)", "2*i/5"),
        ("int(ln(x), x, -1, 1)", "pi*i - 2"),
    ] {
        assert_eq!(
            simplify(&[], text),
            (expected.to_owned(), Some(NOT_REAL.to_owned())),
            "{text}"
        );
    }
}

#[test]
fn a_real_value_and_a_complex_integrand_do_not_warn() {
    for (text, expected) in [
        ("int(x*sqrt(x^4-1), x, -1, 1)", "0"),
        ("int(i*x, x, 0, 1)", "i/2"),
        ("int(exp(i*x), x, 0, pi)", "2*i"),
    ] {
        assert_eq!(simplify(&[], text), (expected.to_owned(), None), "{text}");
    }
}

#[test]
fn the_complex_domain_does_not_warn() {
    let settings = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    let (_, warning) = simplify_in(settings, "int(sqrt(x^2-1), x, 0, 2)");
    assert_eq!(warning, None);
}

#[test]
fn a_parameter_does_not_hide_that_the_value_is_not_real() {
    assert_eq!(
        simplify(&["a > 0"], "int(sqrt(x), x, -a, 0)"),
        ("2*a^(3/2)*i/3".to_owned(), Some(NOT_REAL.to_owned()))
    );
}

#[test]
fn a_value_written_without_the_imaginary_unit_warns_too() {
    for (sign, text, expected) in [
        ("a > 0", "int(ln(x), x, -a, a)", "a*(ln(a) + ln(-a) - 2)"),
        ("a < 0", "int(sqrt(x), x, a, 0)", "-(2*a^(3/2)/3)"),
        ("a < 0", "int(ln(x), x, a, 1)", "-(a*ln(a)) + a - 1"),
    ] {
        assert_eq!(
            simplify(&[sign], text),
            (expected.to_owned(), Some(NOT_REAL.to_owned())),
            "{text}"
        );
    }
}

#[test]
fn a_numeric_value_that_leaves_the_reals_warns() {
    for (text, expected, warns) in [
        ("int(ln(x), x, -1, 1)", "-2 + 3.141592654*i", true),
        ("2*int(ln(x), x, -1, 1)", "-4 + 6.283185307*i", true),
        // No antiderivative is known: the value is numeric only.
        (
            "int(sqrt(sin(x)), x, 0, 2*pi)",
            "2.396280469 + 2.396280469*i",
            true,
        ),
        ("int(1/(x^3 - 3*x + 1), x, 2, 3)", "0.1337033879", false),
        ("int(ln(x), x, 1, 2)", "0.3862943611", false),
        ("sqrt(-2) + int(x, x, 0, 1)", "0.5 + 1.414213562*i", false),
    ] {
        let op = EngineOp::Approximate {
            expr: typed(text),
            digits: 10,
        };
        assert_eq!(
            answer(op, EvalSettings::default()),
            (
                vec![expected.to_owned()],
                None,
                warns.then(|| NOT_REAL.to_owned())
            ),
            "{text}"
        );
    }
}

#[test]
fn a_real_answer_under_the_real_branch_does_not_warn() {
    let op = EngineOp::Simplify {
        expr: typed("int(x^(1/3), x, -8, 0)"),
        options: SimplifyOptions {
            branch: Branch::Real,
            ..SimplifyOptions::default()
        },
    };
    assert_eq!(
        answer(op, EvalSettings::default()),
        (vec!["-12".to_owned()], None, None)
    );
}

#[test]
fn two_integrals_warn_once() {
    let (_, warning) = simplify(&[], "int(sqrt(x), x, -1, 0) + int(ln(x), x, -1, 1)");
    assert_eq!(warning.as_deref(), Some(NOT_REAL));
}
