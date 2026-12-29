//! The Bessel function of the first kind, `BesselJ(n, z)`: numeric values, the elementary form
//! of a half-integer order, the reflection of a negative whole order, and its derivative.

mod common;
use common::*;

use acas_engine::{EngineOp, EvalSettings, SimplifyOptions};

fn simplified_with(text: &str, settings: EvalSettings) -> String {
    canonical_one(run(
        EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        settings,
    ))
}

fn simplified(text: &str) -> String {
    simplified_with(text, EvalSettings::default())
}

fn approximated(text: &str) -> String {
    canonical_one(run_default(EngineOp::Approximate {
        expr: typed(text),
        digits: 10,
    }))
}

#[test]
fn a_value_is_approximated_for_any_order() {
    assert_eq!(approximated("BesselJ(0, 1)"), "0.7651976866");
    assert_eq!(approximated("BesselJ(1/2, 1)"), "0.6713967071");
    assert_eq!(approximated("BesselJ(-5/2, pi/2)"), "1.215854204");
}

#[test]
fn a_half_integer_order_is_elementary() {
    assert_eq!(
        simplified("BesselJ(1/2, z) - sqrt(2/pi)*sin(z)/sqrt(z)"),
        "0"
    );
    assert_eq!(
        simplified("BesselJ(-1/2, z) - sqrt(2/pi)*cos(z)/sqrt(z)"),
        "0"
    );
    assert_eq!(simplified("BesselJ(-5/2, pi/2)"), "12/pi^2");
    let positive = declared(EvalSettings::default(), &["z > 0"]);
    assert_eq!(
        simplified_with(
            "BesselJ(3/2, z) - (sin(z)/z - cos(z))/sqrt(pi*z/2)",
            positive
        ),
        "0"
    );
}

#[test]
fn the_elementary_form_keeps_the_square_root_of_the_argument() {
    // `sqrt(1/z)` differs from `1/sqrt(z)` on the negative axis.
    let got = simplified("BesselJ(1/2, z)");
    assert!(got.contains("sin(z)"), "{got}");
    assert!(!got.contains("sqrt(1/z)"), "{got}");
    assert!(!got.contains("BesselJ"), "{got}");
}

#[test]
fn other_orders_stay_as_they_are() {
    for text in [
        "BesselJ(n, x)",
        "BesselJ(0, x)",
        "BesselJ(1/3, x)",
        "BesselJ(101/2, x)",
    ] {
        assert_eq!(simplified(text), text);
    }
}

#[test]
fn a_negative_whole_order_is_reflected() {
    assert_eq!(simplified("BesselJ(-1, x)"), "-BesselJ(1, x)");
    assert_eq!(simplified("BesselJ(-2, x)"), "BesselJ(2, x)");
}

#[test]
fn the_derivative_of_order_zero_is_the_negated_order_one() {
    assert_eq!(simplified("diff(BesselJ(0, x), x)"), "-BesselJ(1, x)");
}

#[test]
fn a_positive_half_order_vanishes_at_zero() {
    // The elementary form is 0/0 there.
    for text in [
        "BesselJ(1/2, 0)",
        "BesselJ(3/2, 0)",
        "BesselJ(21/2, 0)",
        "BesselJ(1/2, 1 - 1)",
    ] {
        assert_eq!(simplified(text), "0", "{text}");
    }
    let singular = simplified("BesselJ(-1/2, 0)");
    assert!(singular.contains("zoo"), "{singular}");
}
