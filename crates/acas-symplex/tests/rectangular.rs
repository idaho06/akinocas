//! The rectangular form of complex quotients and of `abs` of a complex expression: Simplify and
//! Expand return `re + im*i` for a quotient (or a negative integer power) whose denominator is
//! not real, and `sqrt(re^2 + im^2)` for `abs`; a quotient without `i` is untouched. Inputs are
//! canonical text. A result that is a sum of terms is checked structurally (no complex
//! denominator is left) and by value, so the test does not depend on the order of the terms.

mod common;
use common::canonical_one;

use acas_engine::{
    AngleUnit, CancelToken, Domain, Engine, EngineOp, EngineResponse, Env, EvalSettings,
    SimplifyOptions,
};
use acas_expr::{Expr, Head, parse_canonical, print_canonical};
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

fn run_op(op: EngineOp, settings: EvalSettings) -> EngineResponse {
    let mut req = common::request(op, settings);
    req.env = Env::default();
    SymplexEngine::new().run(&req, &CancelToken::new())
}

fn simplify_in(text: &str, settings: EvalSettings) -> String {
    canonical_one(run_op(
        EngineOp::Simplify {
            expr: canon(text),
            options: SimplifyOptions::default(),
        },
        settings,
    ))
}

fn expand_in(text: &str, settings: EvalSettings) -> String {
    canonical_one(run_op(
        EngineOp::Expand {
            expr: canon(text),
            vars: Vec::new(),
        },
        settings,
    ))
}

fn approximate_in(text: &str, settings: EvalSettings) -> String {
    canonical_one(run_op(
        EngineOp::Approximate {
            expr: canon(text),
            digits: 10,
        },
        settings,
    ))
}

fn check_in(text: &str, settings: EvalSettings) -> String {
    canonical_one(run_op(EngineOp::Check(canon(text)), settings))
}

/// Whether `expr` contains the imaginary unit `i` anywhere.
fn has_i(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(name) => name.as_str() == "i",
        Expr::Node(_, children) => children.iter().any(has_i),
        _ => false,
    }
}

/// Whether `expr` holds a quotient, or a negative integer power, whose denominator has `i`.
fn has_complex_denominator(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Div, children) => {
            children.get(1).is_some_and(has_i) || children.iter().any(has_complex_denominator)
        }
        Expr::Node(Head::Pow, children) => {
            let negative = matches!(children.get(1), Some(Expr::Node(Head::Neg, _)));
            (negative && children.first().is_some_and(has_i))
                || children.iter().any(has_complex_denominator)
        }
        Expr::Node(_, children) => children.iter().any(has_complex_denominator),
        _ => false,
    }
}

fn assert_rectangular(result: &str, input: &str) {
    let parsed = canon(result);
    assert!(
        !has_complex_denominator(&parsed),
        "{input}: a complex denominator is left in {result}"
    );
}

// ---- quotients with a numeric denominator ----

#[test]
fn a_numeric_quotient_is_a_complex_number() {
    for (input, value) in [
        ("(3+4*i)/(1-2*i)", "-1+2*i"),
        ("1/(1+i)", "1/2-i/2"),
        ("2/(3+4*i)", "6/25-8*i/25"),
        ("(1+i)/(1-i)", "i"),
    ] {
        let result = simplify_in(input, real());
        assert_rectangular(&result, input);
        assert_eq!(
            check_in(&format!("{result} = {value}"), real()),
            "true",
            "{input} gave {result}"
        );
    }
}

#[test]
fn a_quotient_that_is_real_comes_out_real() {
    assert_eq!(simplify_in("(1+i)*(3-i)/(2+i)", real()), "2");
    assert_eq!(simplify_in("(2+4*i)/(1+2*i)", real()), "2");
}

#[test]
fn a_negative_power_of_a_complex_number_is_a_complex_number() {
    assert_eq!(simplify_in("(1+i)^(-2)", real()), "-(i/2)");
    assert_eq!(simplify_in("i^(-1)", real()), "-i");
    let result = simplify_in("(1+2*i)^(-1)", real());
    assert_rectangular(&result, "(1+2*i)^(-1)");
}

// ---- quotients with a symbolic part ----

#[test]
fn a_symbolic_numerator_over_a_complex_number_has_a_real_and_an_imaginary_part() {
    let result = simplify_in("(x+i)/(1-2*i)", real());
    assert_rectangular(&result, "(x+i)/(1-2*i)");
    assert_eq!(
        check_in(&format!("re({result}) = x/5 - 2/5"), real()),
        "true",
        "real part of {result}"
    );
    assert_eq!(
        check_in(&format!("im({result}) = 2*x/5 + 1/5"), real()),
        "true",
        "imaginary part of {result}"
    );
}

#[test]
fn a_symbolic_denominator_with_i_is_split_into_its_parts() {
    let result = simplify_in("1/(x+i*y)", real());
    assert_rectangular(&result, "1/(x+i*y)");
    for part in [
        format!("re({result}) = x/(x^2+y^2)"),
        format!("im({result}) = -y/(x^2+y^2)"),
    ] {
        let output = run_op(EngineOp::Check(canon(&part)), real()).expect("checks");
        assert_eq!(print_canonical(&output.results[0]), "true", "{part}");
        assert_eq!(
            output.note.as_deref(),
            Some("holds only where x^2 + y^2 /= 0"),
            "{part}"
        );
    }
}

#[test]
fn a_variable_that_is_not_real_leaves_no_complex_denominator_over_a_number() {
    let result = simplify_in("(z+i)/(1-2*i)", complex());
    assert_rectangular(&result, "(z+i)/(1-2*i)");
    assert!(
        !result.contains("re(") && !result.contains("im("),
        "{result}"
    );
}

#[test]
fn a_symbolic_complex_denominator_with_a_variable_that_is_not_real_is_left_alone() {
    let result = simplify_in("1/(z+i)", complex());
    assert!(
        !result.contains("re(") && !result.contains("im("),
        "{result}"
    );
}

// ---- abs ----

#[test]
fn the_absolute_value_of_a_complex_expression_is_a_root_of_a_sum_of_squares() {
    assert_eq!(simplify_in("abs(3+4*i)", real()), "5");
    assert_eq!(simplify_in("abs(x+i)", real()), "sqrt(x^2 + 1)");
    assert_eq!(simplify_in("abs(x+i*y)", real()), "sqrt(x^2 + y^2)");
}

// ---- Expand ----

#[test]
fn expand_gives_the_same_rectangular_form() {
    let result = expand_in("(3+4*i)/(1-2*i)", real());
    assert_rectangular(&result, "(3+4*i)/(1-2*i)");
    assert_eq!(check_in(&format!("{result} = -1+2*i"), real()), "true");
}

// ---- untouched input ----

#[test]
fn a_quotient_without_i_is_unchanged() {
    for (input, expected) in [
        ("3/4", "3/4"),
        ("x/(1+x)", "x/(x + 1)"),
        ("(x+1)/(x-1)", "(x + 1)/(x - 1)"),
    ] {
        assert_eq!(simplify_in(input, real()), expected, "{input}");
    }
    assert_eq!(expand_in("(x+1)/(x-1)", real()), "2/(x - 1) + 1");
}

// ---- shapes around the pass ----

#[test]
fn a_matrix_entry_is_rewritten() {
    let result = simplify_in("[[1/(1+i), 2]]", real());
    assert_rectangular(&result, "[[1/(1+i), 2]]");
}

#[test]
fn the_degree_mode_scaling_of_a_trig_argument_is_applied_once() {
    let result = simplify_in("sin(30)/(1+i)", degree());
    assert_rectangular(&result, "sin(30)/(1+i)");
    assert_eq!(
        approximate_in(&result, degree()),
        approximate_in("1/4-i/4", degree()),
        "{result}"
    );
}
