//! Sums and integrals with a parameter that has a special case (`sum(r^n,n,1,m)` at `r = 1`,
//! `int(e^(a*x),x)` at `a = 0`) answer a `piecewise`. Each answer is checked by substituting
//! values for the parameters and simplifying, so the checks do not depend on how the engine
//! spells the generic case.

mod common;
use common::*;

use acas_engine::{EngineOp, EngineOutput, SimplifyOptions};
use acas_expr::{Expr, Head, print_canonical, substitute};

fn simplify_expr(expr: Expr) -> Expr {
    let response = run_default(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    });
    match response {
        Ok(EngineOutput {
            mut results,
            note: None,
            warning: None,
        }) if results.len() == 1 => results.remove(0),
        other => panic!("{other:?}"),
    }
}

fn answer(text: &str) -> Expr {
    simplify_expr(typed(text))
}

/// The answer of `text` with each `name = value` substituted, simplified, as canonical text.
fn at(text: &str, values: &[(&str, &str)]) -> String {
    let pairs: Vec<(Expr, Expr)> = values.iter().map(|(n, v)| (typed(n), typed(v))).collect();
    print_canonical(&simplify_expr(substitute(&answer(text), &pairs)))
}

fn assert_piecewise(text: &str) {
    let got = answer(text);
    assert!(
        matches!(&got, Expr::Node(Head::Fn(name), _) if name.as_str() == "piecewise"),
        "{text}: {}",
        print_canonical(&got)
    );
}

#[test]
fn the_geometric_sum_has_a_case_for_ratio_one() {
    let got = answer("sum(r^n, n, 1, m)");
    let Expr::Node(Head::Fn(name), args) = &got else {
        panic!("{}", print_canonical(&got));
    };
    assert_eq!(name.as_str(), "piecewise");
    assert_eq!(print_canonical(&args[0]), "m");
    assert_eq!(print_canonical(&args[1]), "r = 1");
    assert_eq!(at("sum(r^n, n, 1, m)", &[("r", "2"), ("m", "3")]), "14");
    assert_eq!(at("sum(r^n, n, 1, m)", &[("r", "1"), ("m", "3")]), "3");
    assert_eq!(at("sum(r^n, n, 1, m)", &[("r", "3"), ("m", "2")]), "12");
}

#[test]
fn the_sum_from_zero_and_the_sum_between_symbolic_bounds() {
    assert_eq!(at("sum(r^n, n, 0, m)", &[("r", "2"), ("m", "3")]), "15");
    assert_eq!(at("sum(r^n, n, 0, m)", &[("r", "1"), ("m", "3")]), "4");
    assert_eq!(
        at("sum(r^n, n, a, b)", &[("r", "2"), ("a", "1"), ("b", "3")]),
        "14"
    );
    assert_eq!(
        at("sum(r^n, n, a, b)", &[("r", "1"), ("a", "1"), ("b", "3")]),
        "3"
    );
}

#[test]
fn the_sum_of_n_times_a_power_and_of_a_power_of_a_multiple() {
    assert_eq!(at("sum(n*r^n, n, 1, m)", &[("r", "2"), ("m", "3")]), "34");
    assert_eq!(at("sum(n*r^n, n, 1, m)", &[("r", "1"), ("m", "3")]), "6");
    assert_eq!(at("sum(r^(2*n), n, 1, m)", &[("r", "2"), ("m", "2")]), "20");
    assert_eq!(at("sum(r^(2*n), n, 1, m)", &[("r", "-1"), ("m", "2")]), "2");
}

#[test]
fn an_integral_with_a_degenerate_parameter_value_is_a_piecewise() {
    for text in [
        "int(e^(a*x), x)",
        "int(sin(a*x), x)",
        "int(cos(n*x), x)",
        "int(x*e^(a*x), x)",
        "int(1/(a*x + b), x)",
        "int(x^n, x)",
        "int(x^n, x, 1, 2)",
    ] {
        assert_piecewise(text);
    }
}

#[test]
fn the_exponential_and_trigonometric_integrals_have_their_special_case() {
    assert_eq!(at("int(e^(a*x), x)", &[("a", "2"), ("x", "0")]), "1/2");
    assert_eq!(at("int(e^(a*x), x)", &[("a", "0"), ("x", "3")]), "3");
    assert_eq!(at("int(sin(a*x), x)", &[("a", "2"), ("x", "0")]), "-1/2");
    assert_eq!(at("int(sin(a*x), x)", &[("a", "0"), ("x", "3")]), "0");
    assert_eq!(at("int(cos(n*x), x)", &[("n", "2"), ("x", "0")]), "0");
    assert_eq!(at("int(cos(n*x), x)", &[("n", "0"), ("x", "5")]), "5");
    assert_eq!(at("int(x*e^(a*x), x)", &[("a", "0"), ("x", "2")]), "2");
}

#[test]
fn the_power_integral_between_numeric_bounds_has_the_logarithm_at_minus_one() {
    assert_eq!(at("int(x^n, x, 1, 2)", &[("n", "2")]), "7/3");
    assert_eq!(at("int(x^n, x, 1, 2)", &[("n", "-1")]), "ln(2)");
}

#[test]
fn the_indefinite_power_integral_has_the_logarithm_for_exponent_minus_one() {
    assert_eq!(at("int(x^n, x)", &[("n", "-1")]), "ln(abs(x))");
}

#[test]
fn answers_without_a_special_case_are_unchanged() {
    assert_eq!(
        print_canonical(&answer("sum(r^n, n, 1, 5)")),
        "r^5 + r^4 + r^3 + r^2 + r"
    );
    assert_eq!(
        print_canonical(&answer("sum(2^n, n, 1, m)")),
        "2^(m + 1) - 2"
    );
    assert_eq!(print_canonical(&answer("int(x^2, x)")), "x^3/3");
    // The integral over (0, 1) has no closed form for a symbolic exponent: it stays as typed.
    assert_eq!(
        print_canonical(&answer("int(x^n, x, 0, 1)")),
        "int(x^n, x, 0, 1)"
    );
}

// The logarithmic family: an indefinite integral whose special case is a logarithm is the
// antiderivative that is zero at `x = 1`, so its limit at the special exponent is that logarithm.

#[test]
fn the_power_integral_is_zero_at_one() {
    assert_eq!(at("int(x^n, x)", &[("n", "2"), ("x", "1")]), "0");
    assert_eq!(at("int(x^n, x)", &[("n", "2"), ("x", "2")]), "7/3");
    assert_eq!(at("int(x^n, x)", &[("n", "-1"), ("x", "1")]), "0");
    assert_eq!(at("int(x^n, x)", &[("n", "-1"), ("x", "2")]), "ln(2)");
}

#[test]
fn the_power_integral_keeps_its_two_cases() {
    let got = answer("int(x^n, x)");
    let Expr::Node(Head::Fn(name), args) = &got else {
        panic!("{}", print_canonical(&got));
    };
    assert_eq!(name.as_str(), "piecewise");
    assert_eq!(args.len(), 3);
    assert_eq!(print_canonical(&args[1]), "n /= -1");
    assert_eq!(print_canonical(&args[2]), "ln(abs(x))");
}

#[test]
fn the_other_members_of_the_logarithmic_family_are_zero_at_one() {
    assert_eq!(at("int(x^a, x)", &[("a", "2"), ("x", "1")]), "0");
    assert_eq!(at("int(x^a, x)", &[("a", "2"), ("x", "2")]), "7/3");
    assert_eq!(
        at("int(c*x^n, x)", &[("c", "3"), ("n", "2"), ("x", "2")]),
        "7"
    );
    assert_eq!(
        at("int(c*x^n, x)", &[("c", "3"), ("n", "2"), ("x", "1")]),
        "0"
    );
    assert_eq!(at("int(x^n*ln(x), x)", &[("n", "1"), ("x", "1")]), "0");
    assert_eq!(at("int(x^n*ln(x), x)", &[("n", "-1"), ("x", "1")]), "0");
}

#[test]
fn the_derivative_of_the_anchored_integral_is_the_integrand() {
    assert_eq!(at("diff(int(x^n, x), x)", &[("n", "2")]), "x^2");
    assert_eq!(at("diff(int(x^n, x), x)", &[("n", "-1")]), "1/x");
}

#[test]
fn an_integral_without_a_logarithmic_case_is_not_anchored() {
    // `e^(a*x)/a` and `a^x/ln(a)` are not zero at `x = 1`.
    assert_eq!(at("int(e^(a*x), x)", &[("a", "2"), ("x", "0")]), "1/2");
    assert_eq!(at("int(a^x, x)", &[("a", "2"), ("x", "0")]), "1/ln(2)");
    assert_eq!(at("int(a^x, x)", &[("a", "1"), ("x", "3")]), "3");
}

#[test]
fn a_logarithm_in_the_generic_case_alone_is_not_anchored() {
    // The special case `a = 0` is `x/b`; only a logarithm in a special case anchors.
    assert_eq!(
        at("int(1/(a*x + b), x)", &[("a", "1"), ("b", "1"), ("x", "1")]),
        "ln(2)"
    );
}

#[test]
fn a_definite_integral_is_not_anchored() {
    assert_eq!(at("int(x^n, x, 1, 2)", &[("n", "2")]), "7/3");
    assert_eq!(at("int(x^n, x, 2, 3)", &[("n", "2")]), "19/3");
}
