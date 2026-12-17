//! Simplify and Approximate of the reciprocal hyperbolic functions `sech` and `csch` and of the
//! inverse reciprocal functions `asec`, `acsc`, `acoth`, `asech` and `acsch`. Exact values are
//! compared as canonical text; a function that has a plain inverse equals that inverse of the
//! reciprocal argument, so the printed spelling of a result is not pinned.

mod common;
use common::*;

use acas_engine::{EngineOp, SimplifyOptions};
use acas_expr::parse_canonical;

/// The canonical text of the one result of Simplify on the canonical text `text`.
fn simplify(text: &str) -> String {
    let expr = parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    canonical_one(run_default(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    }))
}

/// The value of the canonical text `text`, approximated to 15 digits.
fn value(text: &str) -> f64 {
    let expr = parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    let result = canonical_one(run_default(EngineOp::Approximate { expr, digits: 15 }));
    let (mantissa, exponent) = result.split_once("*10^").unwrap_or((&result, "0"));
    let exponent = exponent.trim_matches(|c| c == '(' || c == ')');
    let mantissa: f64 = mantissa
        .parse()
        .unwrap_or_else(|_| panic!("{text} gave {result}"));
    mantissa * 10f64.powi(exponent.parse().expect("exponent"))
}

#[test]
fn exact_values() {
    for (input, expected) in [
        ("sech(0)", "1"),
        ("asec(2)", "pi/3"),
        ("asec(1)", "0"),
        ("acsc(2)", "pi/6"),
        ("acsc(1)", "pi/2"),
        ("asech(1)", "0"),
    ] {
        assert_eq!(simplify(input), expected, "{input}");
    }
}

#[test]
fn a_function_equals_the_plain_function_of_the_reciprocal() {
    for (input, same_as) in [
        ("acoth(2)", "atanh(1/2)"),
        ("asech(1/2)", "acosh(2)"),
        ("acsch(1)", "asinh(1)"),
        ("acoth(x)", "atanh(1/x)"),
        ("asech(x)", "acosh(1/x)"),
        ("acsch(x)", "asinh(1/x)"),
        ("acsc(x)", "asin(1/x)"),
        ("sech(x)", "1/cosh(x)"),
        ("csch(x)", "1/sinh(x)"),
        ("sech(2*x)", "1/cosh(2*x)"),
        ("diff(sech(x),x)", "diff(1/cosh(x),x)"),
        ("diff(csch(x),x)", "diff(1/sinh(x),x)"),
    ] {
        assert_eq!(simplify(input), simplify(same_as), "{input}");
    }
}

#[test]
fn asec_of_a_symbol_is_the_arccosine_of_the_reciprocal() {
    assert_eq!(simplify("asec(x)"), simplify("acos(1/x)"));
}

#[test]
fn no_result_still_calls_one_of_the_names() {
    for input in [
        "sech(x)",
        "csch(x)",
        "asec(x)",
        "acsc(x)",
        "acoth(x)",
        "asech(x)",
        "acsch(x)",
        "acoth(2)",
        "asech(1/2)",
        "acsch(1)",
        "asec(3)",
        "acsc(3)",
    ] {
        let result = simplify(input);
        for name in [
            "sech(", "csch(", "asec(", "acsc(", "acoth(", "asech(", "acsch(",
        ] {
            assert!(!result.contains(name), "{input} gave {result}");
        }
    }
}

#[test]
fn approximate_values() {
    for (input, want) in [
        ("sech(1)", 0.648_054_273_663_885_4),
        ("csch(1)", 0.850_918_128_239_321_5),
        ("asec(2)", std::f64::consts::FRAC_PI_3),
        ("acsc(2)", std::f64::consts::FRAC_PI_6),
        ("acoth(2)", 0.549_306_144_334_054_8),
        ("asech(1/2)", 1.316_957_896_924_816_7),
        ("acsch(1)", 0.881_373_587_019_543),
    ] {
        let got = value(input);
        assert!((got - want).abs() < 1e-9, "{input}: {got} against {want}");
    }
}
