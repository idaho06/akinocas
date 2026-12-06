//! Check (implementation-plan P4.16; ADR 0018 amendment 2026-12-03; S6 §2). Results are
//! compared as canonical text.

mod common;
use common::*;

use acas_engine::{
    Assumption, Capability, Engine, EngineError, EngineOp, EngineOutput, EngineResponse,
    EvalSettings, OpKind,
};
use acas_expr::{Expr, Name, print_canonical};
use acas_symplex::SymplexEngine;

fn settings(text: &str) -> EvalSettings {
    EvalSettings {
        assumptions: text
            .split(',')
            .map(str::trim)
            .filter(|s| *s != "-")
            .map(|s| Assumption::parse(s).unwrap_or_else(|e| panic!("{s}: {e:?}")))
            .collect(),
        ..EvalSettings::default()
    }
}

fn run(settings: EvalSettings, expr: Expr) -> EngineResponse {
    common::run(EngineOp::Check(expr), settings)
}

/// `result | note` as in the fixture, or the response's debug text.
fn check(assumptions: &str, text: &str) -> String {
    match run(settings(assumptions), typed(text)) {
        Ok(EngineOutput { results, note }) if results.len() == 1 => format!(
            "{} | {}",
            print_canonical(&results[0]),
            note.as_deref().unwrap_or("-")
        ),
        other => format!("{other:?}"),
    }
}

/// `(assumptions, relation, expected "result | note")` from tests/fixtures/check.txt.
fn golden() -> Vec<(String, String, String)> {
    golden_lines(include_str!("fixtures/check.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (assumptions, input) = left.split_once('|').expect("`assumptions | relation`");
            (
                assumptions.trim().to_string(),
                input.trim().to_string(),
                expected,
            )
        })
        .collect()
}

#[test]
fn golden_verdicts() {
    let mut failures = Vec::new();
    for (assumptions, input, expected) in golden() {
        let got = check(&assumptions, &input);
        if got != expected {
            failures.push(format!(
                "{assumptions} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_holds_s6s_pairs() {
    assert!(golden().len() >= 37);
}

#[test]
fn true_and_false_are_symbols() {
    let verdict = |text: &str| match run(EvalSettings::default(), typed(text)) {
        Ok(EngineOutput { mut results, .. }) => results.remove(0),
        other => panic!("{other:?}"),
    };
    assert_eq!(verdict("1 + 1 = 2"), Expr::Sym(Name::new("true")));
    assert_eq!(verdict("1 + 1 = 3"), Expr::Sym(Name::new("false")));
}

#[test]
fn a_note_names_every_variable_in_order() {
    assert_eq!(check("-", "x + y = 1"), "x + y = 1 | depends on x, y");
}

#[test]
fn check_needs_a_relation() {
    assert!(matches!(
        run(EvalSettings::default(), typed("x + 1")),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn the_capabilities_list_check() {
    assert!(
        SymplexEngine::new()
            .capabilities()
            .supports(&Capability::Op(OpKind::Check))
    );
}

#[test]
fn a_note_leaves_out_bound_variables() {
    // P5.0a (Phase 4 follow-up 2): `t` is bound by the integral.
    assert_eq!(
        check("-", "y = x + int(t, t, 0, a)"),
        "y = x + int(t, t, 0, a) | depends on a, x, y"
    );
}

#[test]
fn a_bound_variable_does_not_stop_a_decision() {
    // `k` and `t` are bound by the sum and the integral: these relations hold only numbers.
    assert_eq!(check("-", "sum(k, k, 1, 3) < 7"), "true | -");
    assert_eq!(check("-", "sum(k, k, 1, 3) /= 6"), "false | -");
    assert_eq!(check("-", "int(t, t, 0, 1) < 1"), "true | -");
}
