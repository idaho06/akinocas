//! The f64 evaluator. Values are compared with a
//! relative tolerance, never as exact floats, as the tests also run on Windows.

use std::f64::consts::{E, PI};

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, build};
use acas_plot::{Angle, PlotError, compile};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn names(vars: &[&str]) -> Vec<Name> {
    vars.iter().map(|v| Name::new(*v)).collect()
}

/// The value of `text` over `vars` at `args`, in radians.
fn value(text: &str, vars: &[&str], args: &[f64]) -> f64 {
    value_in(text, vars, args, Angle::Radian)
}

fn value_in(text: &str, vars: &[&str], args: &[f64], angle: Angle) -> f64 {
    compile(&typed(text), &names(vars), angle)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .eval(args)
}

fn close(actual: f64, expected: f64) -> bool {
    actual == expected || (actual - expected).abs() <= 1e-12 * expected.abs().max(1.0)
}

#[track_caller]
fn assert_value(text: &str, vars: &[&str], args: &[f64], expected: f64) {
    let actual = value(text, vars, args);
    assert!(
        close(actual, expected),
        "{text} at {args:?}: {actual} ≠ {expected}"
    );
}

#[track_caller]
fn assert_nan(text: &str, vars: &[&str], args: &[f64]) {
    let actual = value(text, vars, args);
    assert!(
        actual.is_nan(),
        "{text} at {args:?}: {actual}, expected NaN"
    );
}

#[track_caller]
fn assert_refused(text: &str, vars: &[&str], expected: PlotError) {
    let result = compile(&typed(text), &names(vars), Angle::Radian);
    assert_eq!(result.err(), Some(expected), "{text}");
}

fn unsupported(what: &str) -> PlotError {
    PlotError::Unsupported(what.to_string())
}

#[test]
fn numbers() {
    assert_value("42", &[], &[], 42.0);
    assert_value("1.25", &[], &[], 1.25);
    assert_value("3/4", &[], &[], 0.75);
    assert_value("-7", &[], &[], -7.0);
}

#[test]
fn engine_rationals() {
    let rational = Expr::Rational(num_rational::BigRational::new(1.into(), 3.into()));
    let compiled = compile(&rational, &[], Angle::Radian).unwrap();
    assert!(close(compiled.eval(&[]), 1.0 / 3.0));
}

#[test]
fn a_huge_integer_is_infinite_not_an_error() {
    let v = value("10^400", &[], &[]);
    assert!(v.is_infinite() && v > 0.0, "{v}");
}

#[test]
fn eulers_constant_has_a_value_on_both_paths() {
    // The one in `std` is private.
    #[allow(clippy::approx_constant)]
    let gamma = 0.577_215_664_901_532_9;
    assert_value("eulergamma", &[], &[], gamma);
    assert_value("abs(i*eulergamma)", &[], &[], gamma);
}

#[test]
fn catalans_constant_has_a_value_on_both_paths() {
    let g = 0.915_965_594_177_219;
    assert_value("catalanconstant", &[], &[], g);
    assert_value("abs(i*Catalan)", &[], &[], g);
}

#[test]
fn constants() {
    assert_value("pi", &[], &[], PI);
    assert_value("e", &[], &[], E);
}

#[test]
fn arithmetic_in_one_variable() {
    assert_value("x^2 - 3x + 2", &["x"], &[5.0], 12.0);
    assert_value("(x+1)/(x-1)", &["x"], &[3.0], 2.0);
    assert_value("-x", &["x"], &[2.5], -2.5);
    assert_value("2^x", &["x"], &[10.0], 1024.0);
}

#[test]
fn variables_follow_the_given_order() {
    assert_value("x - y", &["x", "y"], &[5.0, 2.0], 3.0);
    assert_value("x - y", &["y", "x"], &[5.0, 2.0], -3.0);
}

#[test]
fn division_by_zero_is_not_finite() {
    assert!(!value("1/x", &["x"], &[0.0]).is_finite());
}

#[test]
fn real_odd_roots_of_negative_numbers() {
    assert_value("(-8)^(1/3)", &[], &[], -2.0);
    assert_value("x^(1/3)", &["x"], &[-27.0], -3.0);
    assert_value("x^(2/3)", &["x"], &[-8.0], 4.0);
    assert_nan("x^(1/2)", &["x"], &[-4.0]);
    assert_nan("x^0.5", &["x"], &[-4.0]);
}

#[test]
fn factorial_of_non_negative_integers() {
    assert_value("x!", &["x"], &[5.0], 120.0);
    assert_value("0!", &[], &[], 1.0);
    assert_nan("x!", &["x"], &[2.5]);
    assert_nan("x!", &["x"], &[-1.0]);
    assert_value("x!!", &["x"], &[5.0], 15.0);
    assert_value("x!!", &["x"], &[6.0], 48.0);
    assert_value("x!!", &["x"], &[0.0], 1.0);
    assert_value("x!!", &["x"], &[-1.0], 1.0);
    assert_nan("x!!", &["x"], &[2.5]);
    assert_nan("x!!", &["x"], &[-2.0]);
}

#[test]
fn elementary_functions() {
    assert_value("sqrt(x)", &["x"], &[9.0], 3.0);
    assert_value("exp(x)", &["x"], &[1.0], E);
    assert_value("ln(x)", &["x"], &[E], 1.0);
    assert_value("abs(x)", &["x"], &[-3.0], 3.0);
    assert_value("sign(x)", &["x"], &[-3.0], -1.0);
    assert_value("sign(x)", &["x"], &[0.0], 0.0);
    assert_value("floor(x)", &["x"], &[-1.5], -2.0);
    assert_value("ceil(x)", &["x"], &[-1.5], -1.0);
}

#[test]
fn log_is_natural_and_takes_a_base() {
    assert_value("log(x)", &["x"], &[E * E], 2.0);
    assert_value("log(x, 2)", &["x"], &[8.0], 3.0);
    assert_value("log(1000, 10)", &[], &[], 3.0);
}

#[test]
fn domain_errors_are_nan() {
    assert_nan("sqrt(x)", &["x"], &[-1.0]);
    assert_nan("ln(x)", &["x"], &[-1.0]);
    assert_nan("asin(x)", &["x"], &[2.0]);
}

#[test]
fn trigonometric_functions_in_radians() {
    assert_value("sin(x)", &["x"], &[PI / 2.0], 1.0);
    assert_value("cos(x)", &["x"], &[0.0], 1.0);
    assert_value("tan(x)", &["x"], &[PI / 4.0], 1.0);
    assert_value("cot(x)", &["x"], &[PI / 4.0], 1.0);
    assert_value("sec(x)", &["x"], &[0.0], 1.0);
    assert_value("csc(x)", &["x"], &[PI / 2.0], 1.0);
}

#[test]
fn inverse_trigonometric_functions() {
    assert_value("asin(x)", &["x"], &[1.0], PI / 2.0);
    assert_value("acos(x)", &["x"], &[1.0], 0.0);
    assert_value("atan(x)", &["x"], &[1.0], PI / 4.0);
    assert_value("acot(x)", &["x"], &[1.0], PI / 4.0);
}

#[test]
fn hyperbolic_functions() {
    assert_value("sinh(x)", &["x"], &[1.0], 1f64.sinh());
    assert_value("cosh(x)", &["x"], &[1.0], 1f64.cosh());
    assert_value("tanh(x)", &["x"], &[1.0], 1f64.tanh());
    assert_value("coth(x)", &["x"], &[1.0], 1.0 / 1f64.tanh());
    assert_value("asinh(x)", &["x"], &[1.0], 1f64.asinh());
    assert_value("acosh(x)", &["x"], &[2.0], 2f64.acosh());
    assert_value("atanh(x)", &["x"], &[0.5], 0.5f64.atanh());
}

#[test]
fn max_min_and_mod() {
    assert_value("max(x, 2, -1)", &["x"], &[1.0], 2.0);
    assert_value("min(x, 2, -1)", &["x"], &[1.0], -1.0);
    assert_value("mod(x, 3)", &["x"], &[7.0], 1.0);
    // The result takes the divisor's sign: x - 3*floor(x/3).
    assert_value("mod(x, 3)", &["x"], &[-7.0], 2.0);
}

#[test]
fn degrees_convert_the_arguments_of_trigonometric_functions() {
    let v = value_in("sin(x)", &["x"], &[90.0], Angle::Degree);
    assert!(close(v, 1.0), "{v}");
    let v = value_in("tan(x)", &["x"], &[45.0], Angle::Degree);
    assert!(close(v, 1.0), "{v}");
    // Hyperbolic functions take no angle.
    let v = value_in("sinh(x)", &["x"], &[1.0], Angle::Degree);
    assert!(close(v, 1f64.sinh()), "{v}");
    let v = value_in("atanh(x)", &["x"], &[0.5], Angle::Degree);
    assert!(close(v, 0.5f64.atanh()), "{v}");
}

#[test]
fn inverse_trigonometric_functions_answer_in_degrees() {
    for (text, at, degrees) in [
        ("asin(x)", 0.5, 30.0),
        ("acos(x)", 0.5, 60.0),
        ("atan(x)", 1.0, 45.0),
        ("acot(x)", 1.0, 45.0),
        ("asec(x)", 2.0, 60.0),
        ("acsc(x)", 2.0, 30.0),
    ] {
        let v = value_in(text, &["x"], &[at], Angle::Degree);
        assert!(close(v, degrees), "{text} at {at}: {v}");
    }
    // The two conversions cancel.
    let v = value_in("sin(asin(x))", &["x"], &[0.3], Angle::Degree);
    assert!(close(v, 0.3), "{v}");
}

#[test]
fn functions_without_an_f64_value_are_refused() {
    assert_refused("erf(x)", &["x"], unsupported("erf"));
    assert_refused("gamma(x)", &["x"], unsupported("gamma"));
    assert_refused("comb(x, 2)", &["x"], unsupported("comb"));
    assert_refused("gcd(x, 2)", &["x"], unsupported("gcd"));
    assert_refused("lcm(x, 2)", &["x"], unsupported("lcm"));
    // A transpose has no f64 value either.
    assert_refused("x`", &["x"], unsupported("transpose"));
    // A declaration has no value.
    assert_refused("x :∈ Real", &["x"], unsupported("a declaration"));
}

#[test]
fn a_huge_rational_keeps_its_value() {
    // A rational whose parts each overflow an f64 keeps its value instead of becoming
    // `inf / inf = NaN`.
    use num_bigint::BigInt;
    use num_rational::BigRational;
    // (10^400 + 1) / 10^399 does not reduce, and both parts overflow an f64.
    let big = BigInt::from(10).pow(400);
    let r = Expr::Rational(BigRational::new(big + 1, BigInt::from(10).pow(399)));
    let f = compile(&r, &names(&[]), Angle::Radian).expect("compiles");
    assert!(close(f.eval(&[]), 10.0), "{}", f.eval(&[]));
    let tiny = Expr::Rational(BigRational::new(BigInt::from(1), BigInt::from(10).pow(400)));
    let f = compile(&tiny, &names(&[]), Angle::Radian).expect("compiles");
    assert_eq!(f.eval(&[]), 0.0);
}

#[test]
fn infinite_constants_are_refused() {
    assert_refused("x + inf", &["x"], unsupported("inf"));
}

#[test]
fn calculus_is_refused() {
    assert_refused("diff(x^2, x)", &["x"], unsupported("diff"));
    assert_refused("int(x^2, x)", &["x"], unsupported("int"));
    assert_refused("sum(k, k, 1, x)", &["x"], unsupported("sum"));
}

#[test]
fn unexpanded_user_functions_are_refused() {
    let call = build::call("f", vec![build::sym("x")]);
    let result = compile(&call, &names(&["x"]), Angle::Radian);
    assert_eq!(result.err(), Some(unsupported("f")));
}

#[test]
fn vectors_and_relations_are_refused() {
    assert_refused("[x, 1]", &["x"], unsupported("a vector"));
    assert_refused("x = 1", &["x"], unsupported("a relation"));
}

#[test]
fn a_free_variable_not_plotted_is_refused() {
    assert_refused("x + a", &["x"], PlotError::FreeVariable("a".to_string()));
}
