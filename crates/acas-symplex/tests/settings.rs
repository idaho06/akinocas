//! Domain, assumptions and angle unit in the adapter (implementation-plan P4.8; S6 §2;
//! research/phase4-probes.md, P4.8). Results are compared as canonical text.

use acas_engine::{
    AngleUnit, Assumption, CancelToken, Domain, Engine, EngineError, EngineOp, EngineOutput,
    EngineRequest, EngineResponse, EvalSettings, SimplifyOptions,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run(settings: EvalSettings, text: &str) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings,
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

/// The canonical text of the one result.
fn simplify(settings: EvalSettings, text: &str) -> String {
    match run(settings, text) {
        Ok(EngineOutput { results, .. }) if results.len() == 1 => print_canonical(&results[0]),
        other => panic!("{text}: {other:?}"),
    }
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

fn assuming(base: EvalSettings, assumptions: &[&str]) -> EvalSettings {
    EvalSettings {
        assumptions: assumptions
            .iter()
            .map(|a| Assumption::parse(a).expect("assumption"))
            .collect(),
        ..base
    }
}

fn degrees() -> EvalSettings {
    EvalSettings {
        angle_unit: AngleUnit::Degree,
        ..EvalSettings::default()
    }
}

// ---------------------------------------------------------------- domain

#[test]
fn variables_are_real_by_default() {
    assert_eq!(real().domain, Domain::Real);
    assert_eq!(simplify(real(), "sqrt(x^2)"), "abs(x)");
    assert_eq!(simplify(real(), "ln(exp(x))"), "x");
    assert_eq!(simplify(real(), "abs(x)^2"), "x^2");
}

#[test]
fn variables_are_complex_in_the_complex_domain() {
    assert_eq!(simplify(complex(), "sqrt(x^2)"), "sqrt(x^2)");
    assert_eq!(simplify(complex(), "ln(exp(x))"), "ln(e^x)");
    assert_eq!(simplify(complex(), "abs(x)^2"), "abs(x)^2");
}

#[test]
fn constants_are_not_declared() {
    // pi, e, i and inf stay constants in either domain.
    assert_eq!(simplify(real(), "sin(pi)"), "0");
    assert_eq!(simplify(real(), "ln(e)"), "1");
    assert_eq!(simplify(real(), "i^2"), "-1");
    assert_eq!(simplify(complex(), "i^2"), "-1");
}

#[test]
fn a_relation_is_simplified_with_the_declarations_on_both_sides() {
    assert_eq!(simplify(real(), "sqrt(x^2) = sqrt(y^2)"), "abs(x) = abs(y)");
}

// ---------------------------------------------------------------- assumptions

#[test]
fn a_positive_variable() {
    let s = assuming(real(), &["x > 0"]);
    assert_eq!(simplify(s.clone(), "sqrt(x^2)"), "x");
    assert_eq!(simplify(s, "x/abs(x)"), "1");
}

#[test]
fn an_assumption_wins_over_the_domain() {
    let s = assuming(complex(), &["x real"]);
    assert_eq!(simplify(s.clone(), "sqrt(x^2)"), "abs(x)");
    // Other variables keep the domain's default.
    assert_eq!(simplify(s, "sqrt(y^2)"), "sqrt(y^2)");
    let s = assuming(real(), &["x complex"]);
    assert_eq!(simplify(s, "sqrt(x^2)"), "sqrt(x^2)");
}

#[test]
fn an_integer_variable_is_real() {
    let s = assuming(complex(), &["n integer"]);
    assert_eq!(simplify(s, "abs(n)^2"), "n^2");
}

#[test]
fn several_assumptions_on_one_variable_combine() {
    let s = assuming(complex(), &["x real", "x >= 0"]);
    assert_eq!(simplify(s, "sqrt(x^2)"), "x");
}

#[test]
fn contradictory_assumptions_are_a_math_error() {
    let s = assuming(real(), &["x > 0", "x < 0"]);
    assert!(
        matches!(run(s, "x + 1"), Err(EngineError::Math(_))),
        "x > 0 and x < 0"
    );
}

#[test]
fn an_assumption_on_an_absent_variable_changes_nothing() {
    let s = assuming(real(), &["t > 0"]);
    assert_eq!(simplify(s, "sqrt(x^2)"), "abs(x)");
}

// ---------------------------------------------------------------- angle unit (P, Unverified)

#[test]
fn radians_are_the_default() {
    assert_eq!(real().angle_unit, AngleUnit::Radian);
    assert_eq!(simplify(real(), "sin(30)"), "sin(30)");
}

#[test]
fn in_degrees_trig_arguments_are_degrees() {
    assert_eq!(simplify(degrees(), "sin(30)"), "1/2");
    assert_eq!(simplify(degrees(), "cos(60)"), "1/2");
    assert_eq!(simplify(degrees(), "tan(45)"), "1");
    assert_eq!(simplify(degrees(), "sin(90) + cos(180)"), "0");
}

#[test]
fn in_degrees_other_functions_are_untouched() {
    assert_eq!(simplify(degrees(), "ln(1)"), "0");
    assert_eq!(simplify(degrees(), "exp(0)"), "1");
}
