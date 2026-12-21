//! Complex values inside a real curve: `re`, `im`, `phase`, `conj`, `abs` of an expression with
//! `i`, and the functions `re`/`im`/… of a complex-valued subexpression evaluate in complex
//! f64 (principal branches); a curve stays real, so a value that is not real is `NaN`, a gap.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, SQRT_2};

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Name, build};
use acas_plot::{Angle, compile};

fn value_in(text: &str, vars: &[&str], args: &[f64], angle: Angle) -> f64 {
    let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let vars: Vec<Name> = vars.iter().map(|v| Name::new(*v)).collect();
    compile(&expr, &vars, angle)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .eval(args)
}

fn value(text: &str, vars: &[&str], args: &[f64]) -> f64 {
    value_in(text, vars, args, Angle::Radian)
}

#[track_caller]
fn assert_value(text: &str, vars: &[&str], args: &[f64], expected: f64) {
    let actual = value(text, vars, args);
    assert!(
        (actual - expected).abs() <= 1e-9 * expected.abs().max(1.0),
        "{text} at {args:?}: {actual} ≠ {expected}"
    );
}

#[track_caller]
fn assert_gap(text: &str, vars: &[&str], args: &[f64]) {
    let actual = value(text, vars, args);
    assert!(actual.is_nan(), "{text} at {args:?}: {actual} is not a gap");
}

// ---- the parts of a complex constant ----

#[test]
fn the_parts_of_a_complex_number() {
    assert_value("re(3 + 4 i)", &[], &[], 3.0);
    assert_value("im(3 + 4 i)", &[], &[], 4.0);
    assert_value("re(conj(3 + 4 i))", &[], &[], 3.0);
    assert_value("im(conj(3 + 4 i))", &[], &[], -4.0);
    assert_value("phase(1 + i)", &[], &[], FRAC_PI_4);
    assert_value("phase(-1)", &[], &[], PI);
    assert_value("abs(3 + 4 i)", &[], &[], 5.0);
    assert_value("re(i^2)", &[], &[], -1.0);
}

#[test]
fn the_parts_of_a_real_variable() {
    assert_value("re(x)", &["x"], &[2.5], 2.5);
    assert_value("im(x)", &["x"], &[2.5], 0.0);
    assert_value("abs(x + i)", &["x"], &[1.0], SQRT_2);
    assert_value("abs(x)", &["x"], &[-3.0], 3.0);
}

#[test]
fn a_complex_arcsine_answers_in_degrees() {
    let imaginary = (2.0 + 3.0_f64.sqrt()).ln().to_degrees();
    for (text, at, expected) in [
        ("re(asin(x))", 0.5, 30.0),
        ("re(asin(x))", 2.0, 90.0),
        ("im(asin(x))", 2.0, -imaginary),
    ] {
        let actual = value_in(text, &["x"], &[at], Angle::Degree);
        assert!(
            (actual - expected).abs() <= 1e-9 * expected.abs(),
            "{text} at {at}: {actual} ≠ {expected}"
        );
    }
}

// ---- the book's complex plots ----

#[test]
fn the_real_and_imaginary_parts_of_i_to_the_n_are_cos_and_sin() {
    for n in [0.0, 0.5, 1.0, 2.0, 3.0, 4.25] {
        assert_value("re(i^n)", &["n"], &[n], (FRAC_PI_2 * n).cos());
        assert_value("im(i^n)", &["n"], &[n], (FRAC_PI_2 * n).sin());
    }
}

#[test]
fn the_parts_of_one_plus_i_to_the_n_spiral_outward() {
    for n in [1.0, 2.0, 3.0, 5.5] {
        let r = SQRT_2.powf(n);
        assert_value("re((1 + i)^n)", &["n"], &[n], r * (FRAC_PI_4 * n).cos());
        assert_value("im((1 + i)^n)", &["n"], &[n], r * (FRAC_PI_4 * n).sin());
    }
}

#[test]
fn the_arcsine_beyond_one_has_the_branch_of_derive() {
    // asin(2) = pi/2 - 1.3169578969i, asin(-2) = -pi/2 + 1.3169578969i.
    let ln_2_plus_sqrt3 = (2.0 + 3.0_f64.sqrt()).ln();
    assert_value("re(asin(x))", &["x"], &[2.0], FRAC_PI_2);
    assert_value("im(asin(x))", &["x"], &[2.0], -ln_2_plus_sqrt3);
    assert_value("re(asin(x))", &["x"], &[-2.0], -FRAC_PI_2);
    assert_value("im(asin(x))", &["x"], &[-2.0], ln_2_plus_sqrt3);
    assert_value("re(asin(x))", &["x"], &[0.5], 0.5_f64.asin());
    assert_value("im(asin(x))", &["x"], &[0.5], 0.0);
    // The plain curve is cut off beyond 1.
    assert_gap("asin(x)", &["x"], &[2.0]);
    assert_value("asin(x)", &["x"], &[0.5], 0.5_f64.asin());
}

#[test]
fn the_parts_of_the_sine_of_a_complex_argument() {
    let (x, k) = (0.7_f64, 2.0_f64);
    assert_value("im(sin(x + k i))", &["x", "k"], &[x, k], x.cos() * k.sinh());
    assert_value("re(sin(x + k i))", &["x", "k"], &[x, k], x.sin() * k.cosh());
    assert_value("re(sin(x + x i))", &["x"], &[x], x.sin() * x.cosh());
}

#[test]
fn roots_and_logarithms_take_their_principal_branch() {
    assert_value("re(sqrt(x))", &["x"], &[-4.0], 0.0);
    assert_value("im(sqrt(x))", &["x"], &[-4.0], 2.0);
    assert_value("re(ln(x))", &["x"], &[-1.0], 0.0);
    assert_value("im(ln(x))", &["x"], &[-1.0], PI);
    assert_value("re(exp(i x))", &["x"], &[0.3], 0.3_f64.cos());
}

// ---- a curve stays real ----

#[test]
fn a_value_that_is_not_real_is_a_gap() {
    assert_gap("x + i", &["x"], &[1.0]);
    assert_gap("i", &[], &[]);
    assert_gap("conj(x + i)", &["x"], &[1.0]);
    assert_value("i * i", &[], &[], -1.0);
    assert_value("conj(x)", &["x"], &[2.0], 2.0);
}

#[test]
fn an_expression_without_complex_parts_keeps_the_real_rules() {
    assert_gap("sqrt(x)", &["x"], &[-1.0]);
    assert_value("x^(1/3)", &["x"], &[-8.0], -2.0);
    assert!(!value("1/x", &["x"], &[0.0]).is_finite());
}

#[test]
fn real_only_functions_apply_to_a_real_argument() {
    assert_value("re(floor(x))", &["x"], &[2.5], 2.0);
    assert_value("max(re(x), 1)", &["x"], &[3.0], 3.0);
    assert_gap("re(floor(x + i))", &["x"], &[2.5]);
}

#[test]
fn the_angle_unit_scales_a_complex_trigonometric_argument() {
    assert!(
        (value_in("re(sin(x))", &["x"], &[90.0], Angle::Degree) - 1.0).abs() < 1e-12,
        "sin(90°)"
    );
}

#[test]
fn an_unsupported_function_is_still_refused_by_name() {
    let expr = build::func("re", vec![build::func("erf", vec![build::sym("x")])]);
    let error = compile(&expr, &[Name::new("x")], Angle::Radian).expect_err("refused");
    assert_eq!(error.to_string(), "cannot plot erf");
}
