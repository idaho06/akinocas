//! The complex-part functions `re`, `im`, `conj` and `phase` through the engine: exact and
//! numeric values, a variable that is not real keeping the call in its result (which parses back
//! as the same function), and `phase` answering in radians in both angle modes. Inputs are
//! canonical text. Results that are complex numbers are decided with `check`, so the test does
//! not depend on the order of the terms of a sum. Also that `i` is the imaginary unit in the
//! real domain too, which is about the variables only.

mod common;
use common::canonical_one;

use acas_engine::{
    AngleUnit, CancelToken, Domain, Engine, EngineOp, EngineResponse, Env, EvalSettings,
    SimplifyOptions,
};
use acas_expr::{Expr, parse_canonical, print_canonical};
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

fn approximate_in(text: &str, digits: u32, settings: EvalSettings) -> String {
    canonical_one(run_op(
        EngineOp::Approximate {
            expr: canon(text),
            digits,
        },
        settings,
    ))
}

fn check_in(text: &str, settings: EvalSettings) -> String {
    canonical_one(run_op(EngineOp::Check(canon(text)), settings))
}

#[test]
fn the_parts_of_a_number_are_exact() {
    for (input, expected) in [
        ("re(3+4*i)", "3"),
        ("im(3+4*i)", "4"),
        ("re(5)", "5"),
        ("im(5)", "0"),
        ("phase(1+i)", "pi/4"),
        ("phase(-1)", "pi"),
        ("phase(1)", "0"),
    ] {
        assert_eq!(simplify_in(input, real()), expected, "{input}");
    }
}

#[test]
fn a_real_variable_is_its_own_real_part() {
    for (input, expected) in [
        ("re(x)", "x"),
        ("im(x)", "0"),
        ("re(x+i*y)", "x"),
        ("im(x+i*y)", "y"),
    ] {
        assert_eq!(simplify_in(input, real()), expected, "{input}");
    }
}

#[test]
fn the_conjugate_negates_the_imaginary_part() {
    for input in [
        "conj(3+4*i) = 3-4*i",
        "conj(x+i*y) = x-i*y",
        "conj(conj(x+i*y)) = x+i*y",
        "conj(5) = 5",
    ] {
        assert_eq!(check_in(input, real()), "true", "{input}");
    }
}

#[test]
fn the_parts_of_a_power_of_i_are_a_cosine_and_a_sine() {
    assert_eq!(simplify_in("re(i^n)", real()), "cos(pi*n/2)");
    assert_eq!(simplify_in("im(i^n)", real()), "sin(pi*n/2)");
}

#[test]
fn the_parts_of_a_list_are_taken_element_by_element() {
    assert_eq!(
        simplify_in("vector([re(i^n), im(i^n)], n, 0, 3)", real()),
        "[[1, 0], [0, 1], [-1, 0], [0, -1]]"
    );
}

#[test]
fn the_parts_approximate_to_decimals() {
    assert_eq!(approximate_in("re(3+4*i)", 10, real()), "3");
    assert_eq!(approximate_in("phase(3+4*i)", 10, real()), "0.927295218");
}

#[test]
fn a_variable_that_is_not_real_keeps_the_call_and_the_result_parses_back() {
    for (input, expected) in [
        ("re(z)", "re(z)"),
        ("im(z)", "im(z)"),
        ("conj(z)", "conj(z)"),
        ("phase(z)", "phase(z)"),
    ] {
        let result = simplify_in(input, complex());
        assert_eq!(result, expected, "{input}");
        assert!(parse_canonical(&result).is_ok(), "{result} does not parse");
    }
}

#[test]
fn the_relation_of_the_parts_is_decided() {
    assert_eq!(check_in("re(x+i*y) = x", real()), "true");
    assert_eq!(check_in("im(x+i*y) = y", real()), "true");
}

#[test]
fn the_phase_is_in_radians_in_degree_mode_too() {
    assert_eq!(simplify_in("phase(1+i)", degree()), "pi/4");
}

#[test]
fn i_is_the_imaginary_unit_in_the_real_domain() {
    for (input, expected) in [("i^2", "-1"), ("i^4", "1"), ("(1+i)^2", "2*i")] {
        assert_eq!(simplify_in(input, real()), expected, "{input}");
    }
    let roots = run_op(
        EngineOp::Solve {
            expr: canon("x^2 = -1"),
            vars: Vec::new(),
        },
        real(),
    )
    .expect("solve")
    .results;
    let texts: Vec<String> = roots.iter().map(print_canonical).collect();
    assert_eq!(texts, ["x = i", "x = -i"]);
}
