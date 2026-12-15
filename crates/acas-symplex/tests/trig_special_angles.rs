//! Simplify of `sin`, `cos`, `tan`, `cot`, `sec` and `csc` at rational multiples of pi: the
//! angles with denominator 5, 8, 10 or 12 come out in radicals, in radian and in degree mode and
//! inside larger expressions; every other angle stays as typed. The radical forms are checked
//! against `f64` values of the angle (the written form of a square root of a difference is not
//! pinned), so the tests do not depend on the order of the printed terms.

mod common;
use common::*;

use std::f64::consts::PI;

use acas_engine::{AngleUnit, EngineOp, EvalSettings, SimplifyOptions, TrigMode};
use acas_expr::parse_canonical;

/// The denominators whose angles Simplify evaluates.
const EVALUATED: [i64; 4] = [5, 8, 10, 12];

/// Denominators at which the angles stay as typed.
const UNTOUCHED: [i64; 8] = [7, 9, 14, 15, 16, 18, 20, 24];

fn degree() -> EvalSettings {
    EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    }
}

fn expanding() -> SimplifyOptions {
    SimplifyOptions {
        trig: TrigMode::Expand,
        ..SimplifyOptions::default()
    }
}

/// The canonical text of the one result of Simplify on the canonical text `text`.
fn simplify_with(text: &str, options: SimplifyOptions, settings: EvalSettings) -> String {
    let expr = parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    canonical_one(run(EngineOp::Simplify { expr, options }, settings))
}

/// The canonical text of the one result of Simplify on `text`, in radian mode.
fn simplify(text: &str) -> String {
    simplify_with(text, SimplifyOptions::default(), EvalSettings::default())
}

/// A number printed as `0`, `-1.5` or `1.5*10^(-12)` as an `f64`.
fn as_f64(text: &str) -> f64 {
    let (mantissa, exponent) = match text.split_once("*10^") {
        Some((m, e)) => (m, e.trim_matches(|c| c == '(' || c == ')')),
        None => (text, "0"),
    };
    let mantissa: f64 = mantissa
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"));
    let exponent: i32 = exponent
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"));
    mantissa * 10f64.powi(exponent)
}

/// The value of the real expression `text` (no trig of numbers needed), approximated to 15 digits.
fn value(text: &str) -> f64 {
    let response = run_default(EngineOp::Approximate {
        expr: typed(text),
        digits: 15,
    });
    as_f64(&canonical_one(response))
}

/// Whether `text` still calls one of the angle functions.
fn calls_trig(text: &str) -> bool {
    ["sin(", "cos(", "tan(", "cot(", "sec(", "csc("]
        .iter()
        .any(|name| text.contains(name))
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The `f64` value of function `name` at `k*pi/n`.
fn reference(name: &str, k: i64, n: i64) -> f64 {
    let angle = k as f64 * PI / n as f64;
    match name {
        "sin" => angle.sin(),
        "cos" => angle.cos(),
        "tan" => angle.tan(),
        "cot" => 1.0 / angle.tan(),
        "sec" => 1.0 / angle.cos(),
        "csc" => 1.0 / angle.sin(),
        other => panic!("no such function: {other}"),
    }
}

#[test]
fn angles_with_denominator_5_8_10_12_evaluate_in_radicals() {
    for name in ["sin", "cos", "tan", "cot", "sec", "csc"] {
        for n in EVALUATED {
            for k in 1..2 * n {
                if gcd(k, n) != 1 {
                    continue;
                }
                let input = format!("{name}({k}*pi/{n})");
                let result = simplify(&input);
                assert!(
                    !calls_trig(&result),
                    "{input} should be exact radicals, got {result}"
                );
                let got = value(&result);
                let want = reference(name, k, n);
                assert!(
                    (got - want).abs() < 1e-9 * want.abs().max(1.0),
                    "{input}: {result} = {got}, expected {want}"
                );
            }
        }
    }
}

#[test]
fn the_values_of_the_twelfth_and_fifth_angles_read_as_in_derive() {
    for (input, expected) in [
        ("sin(pi/12)", "sqrt(6)/4 - sqrt(2)/4"),
        ("cos(5*pi/12)", "sqrt(6)/4 - sqrt(2)/4"),
        ("tan(pi/12)", "2 - sqrt(3)"),
        ("sin(pi/12)^2", "1/2 - sqrt(3)/4"),
        ("sin(pi/12)*cos(pi/12)", "1/4"),
        ("sin(pi/12)^2 + cos(pi/12)^2", "1"),
        ("csc(pi/12)", "sqrt(2) + sqrt(6)"),
        ("cos(pi/5)", "sqrt(5)/4 + 1/4"),
        ("sin(pi/10)", "sqrt(5)/4 - 1/4"),
        ("cos(pi/8)", "sqrt(sqrt(2)/4 + 1/2)"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
}

#[test]
fn a_negative_or_wrapped_angle_keeps_its_sign() {
    for input in [
        "sin(13*pi/12)",
        "cos(-pi/12)",
        "sin(-5*pi/12)",
        "tan(11*pi/12)",
    ] {
        let result = simplify(input);
        assert!(!calls_trig(&result), "{input}: {result}");
    }
    assert_eq!(simplify("sin(13*pi/12)"), "sqrt(2)/4 - sqrt(6)/4");
    assert_eq!(simplify("cos(-pi/12)"), simplify("cos(pi/12)"));
}

#[test]
fn angles_in_degrees_evaluate_in_both_angle_modes() {
    let want = 15f64.to_radians().sin();
    for settings in [EvalSettings::default(), degree()] {
        let result = simplify_with("sin(15*deg)", SimplifyOptions::default(), settings);
        assert!(!calls_trig(&result), "sin(15*deg): {result}");
        assert!((value(&result) - want).abs() < 1e-9, "{result}");
    }
    // A bare number is degrees in degree mode.
    let result = simplify_with("sin(15)", SimplifyOptions::default(), degree());
    assert!(!calls_trig(&result), "sin(15) in degree mode: {result}");
    assert!((value(&result) - want).abs() < 1e-9, "{result}");
    assert_eq!(
        simplify_with(
            "cos(75*deg)",
            SimplifyOptions::default(),
            EvalSettings::default()
        ),
        simplify("sin(pi/12)")
    );
}

#[test]
fn other_denominators_and_other_arguments_stay_as_typed() {
    for n in UNTOUCHED {
        for name in ["sin", "cos"] {
            let input = format!("{name}(pi/{n})");
            assert_eq!(simplify(&input), input, "{input}");
        }
    }
    for input in ["sin(1)", "sin(x)", "cos(x + pi/12)", "tan(pi/7)"] {
        assert_eq!(simplify(input), input, "{input}");
    }
}

#[test]
fn an_evaluated_angle_inside_a_larger_expression_is_evaluated() {
    let result = simplify("x*sin(pi/12) + cos(pi/12)");
    assert!(
        !calls_trig(&result) && !result.contains("pi"),
        "x*sin(pi/12) + cos(pi/12): {result}"
    );
    for x in ["7/10", "-3"] {
        let got = value(&result.replace('x', &format!("({x})")));
        let x_value: f64 = x.split_once('/').map_or_else(
            || x.parse().unwrap(),
            |(p, q)| p.parse::<f64>().unwrap() / q.parse::<f64>().unwrap(),
        );
        let want = x_value * (PI / 12.0).sin() + (PI / 12.0).cos();
        assert!((got - want).abs() < 1e-9, "x = {x}: {got} vs {want}");
    }
}

#[test]
fn check_decides_an_equality_of_exact_values() {
    let response = run_default(EngineOp::Check(typed("sin(pi/12) = (sqrt(6) - sqrt(2))/4")));
    assert_eq!(canonical_one(response), "true");
    let response = run_default(EngineOp::Check(typed("cos(pi/12) = sin(pi/12)")));
    assert_eq!(canonical_one(response), "false");
}

#[test]
fn trigonometry_expand_gives_numeric_coefficients_in_radicals() {
    let result = simplify_with("sin(x + pi/12)", expanding(), EvalSettings::default());
    assert!(
        !result.contains("pi"),
        "sin(x + pi/12) expanded still holds a number angle: {result}"
    );
    for x in ["7/10", "-1/3"] {
        let got = value(&result.replace('x', &format!("({x})")));
        let x_value: f64 = x.split_once('/').map_or_else(
            || x.parse().unwrap(),
            |(p, q)| p.parse::<f64>().unwrap() / q.parse::<f64>().unwrap(),
        );
        let want = (x_value + PI / 12.0).sin();
        assert!((got - want).abs() < 1e-9, "x = {x}: {got} vs {want}");
    }
}

#[test]
fn a_complex_exponential_of_an_evaluated_angle_keeps_its_value() {
    let input = "exp(i*pi/12)";
    let exact = simplify(input);
    let approximate = |text: &str| -> String {
        canonical_one(run_default(EngineOp::Approximate {
            expr: parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}")),
            digits: 10,
        }))
    };
    assert_eq!(
        approximate(&exact),
        approximate(input),
        "{input} gave {exact}"
    );
}
