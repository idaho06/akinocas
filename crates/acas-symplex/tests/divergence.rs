//! Definite integrals that diverge: the signed infinity where every end of the interval and
//! every singular point inside it allows one, and the warning where they do not.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineOutput, SimplifyOptions};
use acas_expr::print_canonical;

/// The result and the warning of Simplify on `text`.
#[track_caller]
fn simplify(text: &str) -> (String, Option<String>) {
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    match run_default(op) {
        Ok(EngineOutput {
            results, warning, ..
        }) if results.len() == 1 => (print_canonical(&results[0]), warning.map(String::from)),
        other => panic!("{text}: {other:?}"),
    }
}

/// Asserts that each integral answers `value` with no warning.
#[track_caller]
fn assert_answers(value: &str, texts: &[&str]) {
    for text in texts {
        assert_eq!(simplify(text), (value.to_owned(), None), "{text}");
    }
}

/// Asserts that `text` stays as typed with exactly `warning`.
#[track_caller]
fn assert_stays(text: &str, warning: &str) {
    assert_eq!(
        simplify(text),
        (print_canonical(&typed(text)), Some(warning.to_owned())),
        "{text}"
    );
}

#[test]
fn both_tails_of_one_sign_give_that_infinity() {
    assert_answers("inf", &["int(x^2, x, -inf, inf)", "int(e^x, x, -inf, inf)"]);
}

#[test]
fn a_pole_with_one_sign_on_both_sides_gives_that_infinity() {
    assert_answers(
        "inf",
        &[
            "int(1/x^2, x, -1, 1)",
            "int(1/abs(x), x, -1, 1)",
            "int(e^(1/x), x, -1, 1)",
            "int(1/(x-1)^2, x, 0, inf)",
            "int(1/cos(x)^2, x, 0, pi)",
            "int(1/(x^2-2)^2, x, 0, 2)",
        ],
    );
    assert_answers("-inf", &["int(-1/x^2, x, -1, 1)"]);
}

#[test]
fn a_singular_end_of_a_negative_integrand_is_minus_inf() {
    assert_answers("-inf", &["int(ln(x)/x, x, 0, 1)"]);
}

#[test]
fn reversed_bounds_negate_the_infinity() {
    assert_answers("-inf", &["int(1/x^2, x, 1, -1)"]);
}

#[test]
fn a_list_of_integrands_is_decided_element_by_element() {
    assert_answers("[inf, 0]", &["int([1/x^2, x], x, -1, 1)"]);
}

#[test]
fn infinities_of_both_signs_stay_with_the_points_named() {
    for (text, points) in [
        ("int(x, x, -inf, inf)", "-inf, inf"),
        ("int(x^3/(x^4+1), x, -inf, inf)", "-inf, inf"),
        ("int(1/x^2 + x, x, -inf, inf)", "-inf, 0, inf"),
        ("int(1/x, x, -1, 1)", "0"),
        ("int(1/x, x, -1, 2)", "0"),
        ("int(tan(x), x, 0, pi)", "pi/2"),
    ] {
        assert_stays(
            text,
            &format!("the integral diverges at x = {points} (inf - inf)"),
        );
    }
}

#[test]
fn a_complex_integrand_gets_no_sign() {
    assert_stays("int(1/x^2 + i, x, 0, 1)", "the integral diverges at x = 0");
}

#[test]
fn an_odd_pole_is_never_given_a_sign() {
    for text in ["int(1/tan(x), x, -1, 1)", "int(1/sin(x), x, -1, 1)"] {
        let (result, warning) = simplify(text);
        assert_eq!(result, print_canonical(&typed(text)), "{text}");
        let warning = warning.unwrap_or_else(|| panic!("{text}: no warning"));
        assert!(warning.contains("x = 0"), "{text}: {warning}");
    }
}

#[test]
fn an_oscillation_is_not_called_divergent() {
    let text = "int(sin(x), x, 0, inf)";
    assert_eq!(simplify(text), (print_canonical(&typed(text)), None));
}

#[test]
fn a_convergent_integral_over_a_singular_point_is_silent() {
    for text in [
        "int(sin(x)/x, x, -1, 1)",
        "int(1/sqrt(abs(x)), x, -1, 1)",
        "int(ln(x), x, 0, 1)",
        "int(1/x^2, x, 1, inf)",
    ] {
        let (result, warning) = simplify(text);
        assert!(
            !result.contains("int(") && !result.contains("inf"),
            "{text}: {result}"
        );
        assert_eq!(warning, None, "{text}");
    }
}
