//! Simplify on a function of a complex constant: `sin`, `cos`, `tan`, `sinh`, `cosh`, `tanh`, `ln`,
//! `exp` (only when both parts are exact), a power with a complex base and `asin`, `acos`, `atan` of
//! a rational beyond 1 or of a pure imaginary are written as `re + im*i`, the hyperbolic parts as
//! `cosh` and `sinh`. Every split is checked three ways: no
//! function of a complex argument is left in the result, its real and imaginary parts have the
//! expected closed forms, and the result approximates to the same number as the typed
//! expression. The parts are compared instead of the sum because symplex orders the terms of a
//! sum its own way. Inputs are canonical text.

mod common;
use common::canonical_one;

use acas_engine::{
    AngleUnit, Branch, CancelToken, Domain, Engine, EngineOp, EvalSettings, SimplifyOptions,
};
use acas_expr::{Expr, Head, parse_canonical};
use acas_symplex::SymplexEngine;

fn canon(text: &str) -> Expr {
    parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn real() -> EvalSettings {
    EvalSettings::default()
}

fn complex() -> EvalSettings {
    EvalSettings {
        domain: Domain::Complex,
        ..EvalSettings::default()
    }
}

fn degree() -> EvalSettings {
    EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    }
}

fn run_op(op: EngineOp, settings: EvalSettings) -> String {
    let req = common::request(op, settings);
    canonical_one(SymplexEngine::new().run(&req, &CancelToken::new()))
}

fn simplify_with(text: &str, options: SimplifyOptions, settings: EvalSettings) -> String {
    run_op(
        EngineOp::Simplify {
            expr: canon(text),
            options,
        },
        settings,
    )
}

fn simplify_in(text: &str, settings: EvalSettings) -> String {
    simplify_with(text, SimplifyOptions::default(), settings)
}

fn approximate(text: &str) -> String {
    run_op(
        EngineOp::Approximate {
            expr: canon(text),
            digits: 8,
        },
        real(),
    )
}

/// The names of the functions the pass evaluates at a complex argument.
const TARGETS: [&str; 12] = [
    "sin", "cos", "tan", "sinh", "cosh", "tanh", "ln", "exp", "sqrt", "asin", "acos", "atan",
];

/// Whether `expr` is a number of absolute value above 1: an integer, a quotient of integers, or
/// the negative of one.
fn beyond_one(expr: &Expr) -> bool {
    match expr {
        Expr::Int(n) => n.magnitude() > &num_bigint::BigUint::from(1u8),
        Expr::Rational(q) => q.numer().magnitude() > q.denom().magnitude(),
        Expr::Node(Head::Neg, children) => children.first().is_some_and(beyond_one),
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [Expr::Int(p), Expr::Int(q)] => p.magnitude() > q.magnitude(),
            _ => false,
        },
        _ => false,
    }
}

/// Whether `expr` has no symbol but the constants `i`, `pi` and `e`, so `approximate` gives a
/// number.
fn is_constant(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(name) => matches!(name.as_str(), "i" | "pi" | "e"),
        Expr::Node(_, children) => children.iter().all(is_constant),
        _ => true,
    }
}

/// Whether `expr` has the imaginary unit anywhere below.
fn has_i(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(name) => name.as_str() == "i",
        Expr::Node(_, children) => children.iter().any(has_i),
        _ => false,
    }
}

/// Whether `expr` still holds a function of a complex argument or a non-integer power of or by a
/// complex number.
fn holds_complex_call(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), children) if TARGETS.contains(&name.as_str()) => {
            children.iter().any(has_i)
                || (matches!(name.as_str(), "asin" | "acos")
                    && children.first().is_some_and(beyond_one))
        }
        Expr::Node(Head::Pow, children) if children.iter().any(has_i) => {
            // An integer power of a complex number is not a call; any other exponent is.
            !matches!(children.get(1), Some(Expr::Int(_)))
        }
        Expr::Node(_, children) => children.iter().any(holds_complex_call),
        _ => false,
    }
}

/// Whether the imaginary unit sits in a denominator of `expr`.
fn i_in_denominator(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Div, children) => {
            children.get(1).is_some_and(has_i) || children.iter().any(i_in_denominator)
        }
        Expr::Node(Head::Pow, children) => {
            let negative = matches!(children.get(1), Some(Expr::Int(n)) if n.sign() == num_bigint::Sign::Minus)
                || matches!(children.get(1), Some(Expr::Node(Head::Neg, _)));
            (negative && children.first().is_some_and(has_i))
                || children.iter().any(i_in_denominator)
        }
        Expr::Node(_, children) => children.iter().any(i_in_denominator),
        _ => false,
    }
}

/// Asserts that Simplify of `input` is split: nothing evaluable at a complex argument is left, the
/// parts of the result are `re` and `im`, and a constant result approximates to the number the
/// input does.
fn assert_split(input: &str, re: &str, im: &str) {
    let result = simplify_in(input, real());
    let parsed = canon(&result);
    assert!(!holds_complex_call(&parsed), "{input}: {result}");
    // A nonzero imaginary part shows as the unit in the result; a zero one does not.
    assert_eq!(has_i(&parsed), im != "0", "{input}: {result}");
    assert_eq!(
        simplify_in(&format!("re({result})"), real()),
        re,
        "{input}: {result}"
    );
    assert_eq!(
        simplify_in(&format!("im({result})"), real()),
        im,
        "{input}: {result}"
    );
    if is_constant(&parsed) {
        assert_eq!(
            approximate(&result),
            approximate(input),
            "{input}: {result}"
        );
    }
}

/// Asserts that Simplify of `input` is split and has no closed-form parts to compare: only the
/// two checks that need no spelling.
fn assert_split_by_value(input: &str) {
    let result = simplify_in(input, real());
    assert!(!holds_complex_call(&canon(&result)), "{input}: {result}");
    assert!(has_i(&canon(&result)), "{input}: {result}");
    assert_eq!(
        approximate(&result),
        approximate(input),
        "{input}: {result}"
    );
}

// ---------------------------------------------------------------- trigonometric functions

#[test]
fn the_sine_of_a_complex_number_splits_into_a_sine_and_a_cosine_times_hyperbolics() {
    assert_split("sin(3+4*i)", "sin(3)*cosh(4)", "cos(3)*sinh(4)");
}

#[test]
fn the_cosine_of_a_complex_number_splits() {
    assert_split("cos(3+4*i)", "cos(3)*cosh(4)", "-(sin(3)*sinh(4))");
}

#[test]
fn the_tangent_of_a_complex_number_splits() {
    assert_split(
        "tan(1+i)",
        "sin(2)/(cos(2) + cosh(2))",
        "sinh(2)/(cos(2) + cosh(2))",
    );
}

#[test]
fn a_pure_imaginary_argument_gives_a_real_cosine() {
    assert_eq!(simplify_in("cos(i)", real()), "cosh(1)");
}

#[test]
fn a_real_variable_in_the_argument_stays_a_symbol() {
    assert_split("sin(x+i*y)", "sin(x)*cosh(y)", "cos(x)*sinh(y)");
    assert_split("cos(x+i*y)", "cos(x)*cosh(y)", "-(sin(x)*sinh(y))");
}

// ---------------------------------------------------------------- hyperbolic functions

#[test]
fn the_hyperbolic_functions_of_a_complex_number_split() {
    assert_split("sinh(1+i)", "cos(1)*sinh(1)", "sin(1)*cosh(1)");
    assert_split("cosh(3+4*i)", "cos(4)*cosh(3)", "sin(4)*sinh(3)");
    assert_split(
        "tanh(1+i)",
        "sinh(2)/(cos(2) + cosh(2))",
        "sin(2)/(cos(2) + cosh(2))",
    );
}

// ---------------------------------------------------------------- exp

#[test]
fn an_exponential_splits_when_its_parts_are_exact() {
    assert_split("exp(i*pi/3)", "1/2", "sqrt(3)/2");
}

#[test]
fn an_exponential_with_inexact_parts_stays_as_typed() {
    assert_eq!(simplify_in("exp(1+i)", real()), "e^(1 + i)");
    assert_eq!(simplify_in("e^i", real()), "e^i");
}

// ---------------------------------------------------------------- ln

#[test]
fn the_logarithm_of_a_complex_number_splits() {
    assert_split("ln(1+i)", "ln(2)/2", "pi/4");
    assert_split("ln(3+4*i)", "ln(5)", "atan(4/3)");
}

#[test]
fn the_logarithm_of_a_negative_number_is_complex() {
    assert_split("ln(-2)", "ln(2)", "pi");
}

// ---------------------------------------------------------------- powers

#[test]
fn a_fractional_power_of_a_complex_number_splits() {
    assert_split("sqrt(i)", "sqrt(2)/2", "sqrt(2)/2");
    assert_split("(3+4*i)^(1/2)", "2", "1");
    assert_split_by_value("(1+i)^(1/2)");
}

#[test]
fn a_complex_power_of_a_complex_base_splits() {
    assert_split("i^i", "e^-(pi/2)", "0");
    assert_split_by_value("(1+i)^(1+i)");
}

#[test]
fn a_real_base_with_a_complex_exponent_stays_as_typed() {
    assert_eq!(simplify_in("2^(1+i)", real()), "2^(1 + i)");
}

// ---------------------------------------------------------------- around the split

#[test]
fn an_identity_that_symplex_knows_is_not_split() {
    assert_eq!(simplify_in("sin(3+4*i)^2+cos(3+4*i)^2", real()), "1");
}

#[test]
fn a_sum_of_conjugate_arguments_is_real() {
    assert_eq!(
        simplify_in("re(sin(1+i)+sin(1-i))", real()),
        "2*sin(1)*cosh(1)"
    );
    let result = simplify_in("sin(1+i)+sin(1-i)", real());
    assert!(!has_i(&canon(&result)), "{result}");
}

#[test]
fn every_term_of_a_sum_and_every_factor_of_a_product_splits() {
    assert_split_by_value("sin(1+i)+cos(1+i)+tan(1+i)");
    assert_split_by_value("(2+i)*sin(3+4*i)");
    assert_split_by_value("sin(3+4*i)*cos(3+4*i)");
}

#[test]
fn a_function_inside_a_denominator_leaves_no_complex_denominator() {
    for input in ["sec(3+4*i)", "1/cos(3+4*i)", "1/tan(1+i)"] {
        let result = simplify_in(input, real());
        let parsed = canon(&result);
        assert!(!holds_complex_call(&parsed), "{input}: {result}");
        assert!(!i_in_denominator(&parsed), "{input}: {result}");
        assert_eq!(
            approximate(&result),
            approximate(input),
            "{input}: {result}"
        );
    }
}

#[test]
fn every_entry_of_a_vector_splits() {
    let result = simplify_in("[sin(3+4*i), 1]", real());
    let parsed = canon(&result);
    assert!(!holds_complex_call(&parsed), "{result}");
    assert!(result.ends_with(", 1]"), "{result}");
}

#[test]
fn the_parts_of_the_same_inputs_are_unchanged() {
    assert_eq!(simplify_in("re(sin(3+4*i))", real()), "sin(3)*cosh(4)");
    assert_eq!(simplify_in("im(ln(1+i))", real()), "pi/4");
    assert_eq!(simplify_in("abs(3+4*i)", real()), "5");
}

// ---------------------------------------------------------------- what stays as typed

#[test]
fn a_real_argument_is_left_alone() {
    assert_eq!(simplify_in("sin(2)", real()), "sin(2)");
    assert_eq!(simplify_in("sin(x)", real()), "sin(x)");
    assert_eq!(simplify_in("ln(2)", real()), "ln(2)");
}

#[test]
fn a_variable_that_is_not_real_keeps_the_call() {
    assert_eq!(simplify_in("sin(z+i)", complex()), "sin(z + i)");
}

#[test]
fn the_angle_unit_does_not_change_the_pass() {
    assert_eq!(simplify_in("sin(30)", degree()), "1/2");
    assert_eq!(simplify_in("sin(30)", real()), "sin(30)");
}

#[test]
fn the_branch_does_not_change_the_split() {
    for branch in [Branch::Principal, Branch::Real, Branch::Any] {
        let options = SimplifyOptions {
            branch,
            ..SimplifyOptions::default()
        };
        let result = simplify_with("sin(3+4*i)", options, real());
        assert!(!holds_complex_call(&canon(&result)), "{branch:?}: {result}");
        assert_eq!(
            approximate(&result),
            approximate("sin(3+4*i)"),
            "{branch:?}"
        );
    }
}

// ---------------------------------------------------------------- inverse functions

#[test]
fn the_inverse_sine_of_a_real_number_beyond_one_is_complex() {
    assert_split_by_value("asin(2)");
    assert_split_by_value("asin(-2)");
    assert_split_by_value("asin(5/3)");
    assert_eq!(simplify_in("re(asin(2))", real()), "pi/2");
    assert_eq!(simplify_in("re(asin(-2))", real()), "-(pi/2)");
    assert_eq!(simplify_in("re(asin(5/3))", real()), "pi/2");
}

#[test]
fn the_inverse_sine_below_minus_one_is_the_negative_of_the_one_above_one() {
    let above = simplify_in("im(asin(2))", real());
    let below = simplify_in("im(asin(-2))", real());
    assert_eq!(simplify_in(&format!("({above}) + ({below})"), real()), "0");
}

#[test]
fn the_inverse_cosine_of_a_real_number_beyond_one_is_complex() {
    assert_split_by_value("acos(2)");
    assert_split_by_value("acos(-2)");
    assert_eq!(simplify_in("re(acos(2))", real()), "0");
    assert_eq!(simplify_in("re(acos(-2))", real()), "pi");
}

#[test]
fn the_inverse_sine_and_cosine_of_a_pure_imaginary_are_complex() {
    assert_split_by_value("asin(i)");
    assert_split_by_value("asin(-i)");
    assert_split_by_value("asin(2*i)");
    assert_split_by_value("acos(i)");
    assert_eq!(simplify_in("re(asin(i))", real()), "0");
    assert_eq!(simplify_in("re(acos(i))", real()), "pi/2");
}

#[test]
fn the_inverse_tangent_of_a_pure_imaginary_inside_the_unit_disc_is_imaginary() {
    assert_split_by_value("atan(i/2)");
    assert_split_by_value("atan(-i/2)");
    assert_split_by_value("atan(3*i/4)");
    assert_eq!(simplify_in("re(atan(i/2))", real()), "0");
}

#[test]
fn the_inverse_sine_and_cosine_of_a_negative_imaginary_use_the_positive_logarithm() {
    assert_eq!(simplify_in("im(asin(-i))", real()), "-ln(sqrt(2) + 1)");
    assert_eq!(simplify_in("im(acos(-i))", real()), "ln(sqrt(2) + 1)");
}

#[test]
fn the_inverse_tangent_of_a_negative_imaginary_has_no_logarithm_of_a_fraction() {
    assert_eq!(simplify_in("im(atan(-i/2))", real()), "-(ln(3)/2)");
    assert_eq!(simplify_in("im(atan(-3*i/4))", real()), "-(ln(7)/2)");
}

#[test]
fn the_inverse_functions_in_a_larger_expression_split() {
    assert_split_by_value("2*asin(2)+1");
    assert_split_by_value("asin(2)^2");
}

#[test]
fn an_inverse_function_that_is_real_or_undecided_stays_as_typed() {
    for input in ["asin(1/3)", "asin(x)", "acos(x)", "atan(2*i)", "asin(z)"] {
        assert_eq!(simplify_in(input, complex()), input, "{input}");
    }
    assert_eq!(simplify_in("asin(1)", real()), "pi/2");
}
