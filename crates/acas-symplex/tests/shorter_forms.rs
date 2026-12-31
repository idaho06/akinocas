//! Simplify picks the shorter of two equal forms: constant sums that mix `asin` or `acos` with
//! `atan`, and products of the sign and the absolute value of one real expression.

mod common;
use common::*;

use acas_engine::{Domain, EngineOp, EvalSettings, SimplifyOptions};

fn simplified_in(settings: EvalSettings, text: &str) -> String {
    canonical_one(run(
        EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        settings,
    ))
}

fn simplified(text: &str) -> String {
    simplified_in(EvalSettings::default(), text)
}

#[test]
fn inverse_functions_that_add_up_to_a_right_angle_fold() {
    assert_eq!(simplified("asin(sqrt(3)/3) + atan(sqrt(2))"), "pi/2");
    assert_eq!(
        simplified("-pi - 2*sqrt(2)*asin(sqrt(3)/3) - 2*sqrt(2)*atan(sqrt(2)) + 2*sqrt(2)*pi"),
        "(sqrt(2) - 1)*pi"
    );
    assert_eq!(
        simplified("int(sqrt(1 - x^2)/(1 + x^2), x, -1, 1)"),
        "(sqrt(2) - 1)*pi"
    );
}

#[test]
fn inverse_functions_that_do_not_fold_keep_their_form() {
    for text in [
        "asin(1/3) + atan(2)",
        "asin(sqrt(3)/3)",
        "asin(x) + atan(2)",
    ] {
        let once = simplified(text);
        assert_eq!(simplified(&once), once, "{text}");
        assert!(once.contains("asin"), "{text}: {once}");
    }
}

#[test]
fn the_sign_over_the_absolute_value_is_the_reciprocal() {
    assert_eq!(simplified("sign(x)/abs(x)"), "1/x");
    assert_eq!(
        simplified("sign(x^2 - y^2)/abs(x^2 - y^2)"),
        "1/(x^2 - y^2)"
    );
}

#[test]
fn an_antiderivative_of_a_logarithm_of_an_absolute_value_is_short() {
    assert_eq!(
        simplified("int(ln(abs(x^2 - y^2)), x)"),
        "-(y*ln(abs(x - y))) + x*ln(abs(x^2 - y^2)) + y*ln(abs(x + y)) - 2*x"
    );
}

#[test]
fn a_sign_alone_and_a_complex_argument_keep_their_form() {
    assert_eq!(simplified("sign(x)"), "sign(x)");
    assert_eq!(simplified("sign(x) + abs(x)"), "abs(x) + sign(x)");
    let complex = EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    };
    assert_eq!(simplified_in(complex, "sign(x)/abs(x)"), "sign(x)/abs(x)");
}
