//! The Bessel function of the first kind, `BesselJ(n, z)`: numeric values, the elementary form
//! of a half-integer order, the reflection of a negative whole order, its derivative, and the
//! same forms in Expand, Factor, Check and Solve.

mod common;
use common::*;

use acas_engine::{AngleUnit, EngineOp, EvalSettings, SimplifyOptions};
use acas_expr::{Name, print_canonical};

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

fn degrees() -> EvalSettings {
    EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..Default::default()
    }
}

fn checked(text: &str, settings: EvalSettings) -> String {
    canonical_one(run(EngineOp::Check(typed(text)), settings))
}

/// The solutions of `text` in `x` between `lower` and `upper`.
fn solutions_between(text: &str, lower: &str, upper: &str) -> Vec<String> {
    let response = run_default(EngineOp::SolveGeneral {
        expr: typed(text),
        var: Some(Name::new("x")),
        interval: Some((typed(lower), typed(upper))),
    });
    let output = response.unwrap_or_else(|e| panic!("{text}: {e:?}"));
    output.results.iter().map(print_canonical).collect()
}

#[test]
fn check_proves_the_elementary_form() {
    let identity = "BesselJ(1/2, z) = sqrt(2/pi)*sin(z)/sqrt(z)";
    let output = run_default(EngineOp::Check(typed(identity))).expect("checks");
    assert_eq!(print_canonical(&output.results[0]), "true");
    assert_eq!(output.note.as_deref(), Some("holds only where z /= 0"));
    assert_eq!(
        checked("BesselJ(-2, z) = BesselJ(2, z)", EvalSettings::default()),
        "true"
    );
    assert_eq!(
        checked("BesselJ(3/2, 0) = 0", EvalSettings::default()),
        "true"
    );
}

#[test]
fn the_sine_of_the_elementary_form_reads_radians_in_degree_mode() {
    // `pi` is the argument of the Bessel function, not an angle in degrees: its sine is 0.
    assert_eq!(checked("BesselJ(1/2, pi) = 0", degrees()), "true");
}

#[test]
fn expand_and_factor_use_the_elementary_form() {
    for text in ["BesselJ(1/2, z)*(1 + z)", "BesselJ(1/2, z)"] {
        let expanded = canonical_one(run_default(EngineOp::Expand {
            expr: typed(text),
            vars: Vec::new(),
        }));
        let factored = canonical_one(run_default(EngineOp::Factor {
            expr: typed(text),
            amount: acas_engine::FactorAmount::Rational,
            vars: Vec::new(),
        }));
        for got in [expanded, factored] {
            assert!(got.contains("sin(z)") && !got.contains("BesselJ"), "{got}");
        }
    }
}

#[test]
fn solve_finds_the_zeros_of_a_negative_half_order() {
    assert_eq!(
        solutions_between("BesselJ(-1/2, x) = 0", "1", "8"),
        ["x = pi/2", "x = 3*pi/2", "x = 5*pi/2"]
    );
}

#[test]
fn solve_does_not_lose_the_root_of_a_positive_half_order_at_zero() {
    // J_{1/2}(0) = 0, where the elementary form is 0/0: solving that form would drop the
    // root, so the equation is left unsolved instead.
    let response = run_default(EngineOp::SolveGeneral {
        expr: typed("BesselJ(1/2, x) = 0"),
        var: Some(Name::new("x")),
        interval: Some((typed("0"), typed("4"))),
    });
    let got = format!("{response:?}");
    assert!(response.is_err() || got.contains("BesselJ"), "{got}");
}

#[test]
fn approximate_keeps_the_native_value_near_zero() {
    assert_eq!(
        approximated("BesselJ(3/2, 1/10^8)"),
        "0.0000000000002659615203"
    );
}

#[test]
fn an_unsolved_equation_shows_no_first_power() {
    let response = run_default(EngineOp::Solve {
        expr: typed("BesselJ(-3/2, x) = 0"),
        vars: vec![Name::new("x")],
    });
    let output = response.unwrap_or_else(|e| panic!("{e:?}"));
    let echoed = print_canonical(&output.results[0]);
    assert!(!echoed.contains("^1"), "{echoed}");
}
