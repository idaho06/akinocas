//! Answers that are easy to get wrong: numeric integrals with an endpoint singularity, integrals
//! that leave the reals, antiderivatives of roots of powers, identities of inverse and special
//! functions, factorial quotients, orders between values that are not real, the conditions of
//! powers of zero and equations with a parameter whose candidates are not all roots.

mod common;
use common::*;

use acas_engine::{
    Assumption, EngineOp, EngineOutput, EngineResponse, EvalSettings, SimplifyOptions,
};
use acas_expr::{Name, print_canonical};

fn answer(response: EngineResponse, text: &str) -> String {
    match response {
        Ok(EngineOutput {
            results,
            warning: None,
            ..
        }) if results.len() == 1 => print_canonical(&results[0]),
        other => format!("{text}: {other:?}"),
    }
}

fn simplify_in(assumptions: &[&str], text: &str) -> String {
    let settings = EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|text| Assumption::parse(text).expect("assumption"))
            .collect(),
        ..EvalSettings::default()
    };
    let op = EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    };
    answer(run(op, settings), text)
}

#[track_caller]
fn assert_simplified(cases: &[(&str, &str)]) {
    for (input, expected) in cases {
        assert_eq!(simplify_in(&[], input), *expected, "{input}");
    }
}

#[test]
fn a_numeric_integral_with_a_singular_end_has_its_value() {
    // The first is π²/8.
    for (input, expected) in [
        ("int(atanh(x)/x, x, 0, 1)", "1.23370055014"),
        ("int(x^2/(1-cos(x)), x, 0, 1)", "2.05727078443"),
        ("int((1-x/tan(x))/x^2, x, 0, 1)", "0.341196846048"),
    ] {
        let op = EngineOp::Approximate {
            expr: typed(input),
            digits: 12,
        };
        assert_eq!(answer(run_default(op), input), expected, "{input}");
    }
}

#[test]
fn an_exact_integral_with_singular_ends() {
    assert_simplified(&[("int(x/sqrt(x*(1-x)), x, 0, 1)", "pi/2")]);
}

#[test]
fn an_integral_through_values_that_are_not_real_has_its_complex_value() {
    assert_simplified(&[
        (
            "int(sqrt(x^2-1), x, 0, 2)",
            "sqrt(3) - ln(sqrt(3) + 2)/2 + pi*i/4",
        ),
        ("int(sqrt(x^3), x, -1, 0)", "2*i/5"),
        ("int(x*sqrt(x^4-1), x, -1, 1)", "0"),
    ]);
}

#[test]
fn identities_of_inverse_and_error_functions_hold() {
    assert_simplified(&[
        ("asin(x)+acos(x)", "pi/2"),
        ("erf(x)+Erfc(x)", "1"),
        ("2*asin(x)+3*acos(x)", "3*pi/2 - asin(x)"),
    ]);
    assert_eq!(simplify_in(&["x > 0"], "atan(x)+atan(1/x)"), "pi/2");
}

#[test]
fn factorial_and_gamma_quotients_cancel() {
    assert_simplified(&[
        ("(n+2)!/(n+4)!", "1/((n + 3)*(n + 4))"),
        ("(n+1)! - (n+1)*n!", "0"),
        ("gamma(x+3)/gamma(x)", "x*(x + 1)*(x + 2)"),
    ]);
}

#[test]
fn an_order_with_a_value_that_is_not_real_is_false() {
    for input in ["i < 1", "1+i > i", "sqrt(-2) > 1", "acos(2) > 0"] {
        let got = run_default(EngineOp::Check(typed(input)));
        assert_eq!(answer(got, input), "false", "{input}");
    }
}

#[test]
fn a_power_of_zero_carries_its_condition() {
    assert_simplified(&[
        ("0*0^y", "piecewise(0, y >= 0)"),
        ("x*floor(x)/floor(x)", "x*piecewise(1, floor(x) /= 0)"),
    ]);
}

#[test]
fn an_antiderivative_of_a_root_of_a_power_holds_for_both_signs() {
    assert_simplified(&[
        ("int(sqrt(x^3), x)", "2*x*sqrt(x^3)/5"),
        ("int(sqrt(x^5), x)", "2*x*sqrt(x^5)/7"),
        ("int(1/sqrt(x^3), x)", "-(2*x/sqrt(x^3))"),
        ("int(sqrt((2x+1)^3), x)", "sqrt((2*x + 1)^3)*(2*x + 1)/5"),
        ("int(1/abs(x), x)", "x*ln(abs(x))/abs(x)"),
        (
            "int(sqrt(1-x)*sqrt(1+x), x)",
            "x*sqrt(1 - x^2)/2 + asin(x)/2",
        ),
    ]);
}

#[test]
fn a_symmetric_integral_is_zero() {
    assert_simplified(&[("int(sin(x)*ln(x^2), x, -2, 2)", "0")]);
}

#[test]
fn a_numeric_integral_over_the_whole_line_has_its_value() {
    for (input, expected) in [
        (
            "int(1 - exp(-exp(-(x-50)^2)), x, -inf, inf)",
            "1.28514452096",
        ),
        (
            "int(ln(cosh(x/30)) - x/30 + ln(2), x, 0, inf)",
            "12.3370055014",
        ),
    ] {
        let op = EngineOp::Approximate {
            expr: typed(input),
            digits: 12,
        };
        assert_eq!(answer(run_default(op), input), expected, "{input}");
    }
}

#[test]
fn only_the_roots_of_an_equation_with_a_parameter_are_listed() {
    for (assumptions, equation, expected) in [
        (
            &["a > 0"][..],
            "ln(a*x) + ln(x) = 1",
            &["x = sqrt(e/a)"][..],
        ),
        (&["a < 0"], "abs(x) = a", &[]),
        (&[], "c^x = c^d", &["x = d"]),
        (&[], "x^2 + (c+1)*x = 0", &["x = 0", "x = -c - 1"]),
        (&[], "exp(2x) + (c+1)*exp(x) = 0", &["x = ln(-c - 1)"]),
        (&[], "(x^2 - (1/a)^2)/(x - 1/a) = 0", &["x = -(1/a)"]),
    ] {
        let op = EngineOp::Solve {
            expr: typed(equation),
            vars: vec![Name::new("x")],
        };
        let settings = declared(EvalSettings::default(), assumptions);
        let results = run(op, settings).expect("solve").results;
        let texts: Vec<String> = results.iter().map(print_canonical).collect();
        assert_eq!(texts, expected, "{equation}");
    }
}
