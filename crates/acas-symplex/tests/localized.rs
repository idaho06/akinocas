//! The engine's notes, warnings and errors rendered in Spanish; each reads in English as it
//! is, and keeps both across the worker's protocol.

mod common;
use common::*;

use acas_engine::{Domain, EngineError, EngineOp, EngineOutput, EvalSettings};
use acas_i18n::{Lang, Text};

fn solve(text: &str, settings: EvalSettings) -> EngineOutput {
    let op = EngineOp::Solve {
        expr: typed(text),
        vars: Vec::new(),
    };
    run(op, settings).expect("solves")
}

fn real() -> EvalSettings {
    EvalSettings {
        domain: Domain::Real,
        ..EvalSettings::default()
    }
}

fn check(text: &str) -> EngineOutput {
    run(EngineOp::Check(typed(text)), EvalSettings::default()).expect("checks")
}

#[track_caller]
fn assert_says(text: &Option<Text>, english: &str, spanish: &str) {
    let text = text.as_ref().expect("a text");
    assert_eq!(text, english);
    assert_eq!(text.render(Lang::Es), spanish);
    let wire = serde_json::to_string(text).expect("serializes");
    let back: Text = serde_json::from_str(&wire).expect("parses");
    assert_eq!(back.render(Lang::Es), spanish);
}

#[test]
fn an_equation_with_no_solutions_says_so() {
    let output = solve("x = x + 1", real());
    assert_says(
        &output.note,
        "No solutions found",
        "No se han encontrado soluciones",
    );
}

#[test]
fn a_verdict_that_cannot_be_decided_says_so() {
    let output = check("[1, 2] = x");
    let note = output.note.expect("a note");
    assert_ne!(note.render(Lang::Es), note.as_str());
}

#[test]
fn an_unsupported_request_reads_in_spanish() {
    let error =
        run(EngineOp::Check(typed("x + 1")), EvalSettings::default()).expect_err("not a relation");
    assert_eq!(
        error,
        EngineError::Unsupported("Check needs a relation".into())
    );
    assert_eq!(
        error.render(Lang::Es),
        "no admitido: Comprobar necesita una relación"
    );
    assert_eq!(error.render(Lang::En), error.to_string());
}

#[test]
fn a_divergence_found_numerically_reads_in_spanish() {
    let op = EngineOp::Approximate {
        expr: typed("int(1/(t + sin(t)), t, 1, inf)"),
        digits: 6,
    };
    let Err(EngineError::Math(message)) = run(op, EvalSettings::default()) else {
        panic!("a math error");
    };
    assert_says(
        &Some(message),
        "the integral diverges at t = inf",
        "la integral diverge en t = inf",
    );
}

#[test]
fn the_conditions_of_a_verdict_read_in_spanish() {
    assert_says(
        &check("x/x = 1").note,
        "holds only where x /= 0",
        "solo vale donde x /= 0",
    );
    assert_says(
        &check("sqrt(x) + 1 > sqrt(x)").note,
        "depends on x: true where x >= 0",
        "depende de x: se cumple donde x >= 0",
    );
}
