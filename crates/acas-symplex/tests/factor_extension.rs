//! Factor with the amounts raDical and Complex (implementation-plan P4.13; ADR 0024;
//! derive-reference §2b check 10). Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{Capability, Engine, EngineOp, EngineResponse, FactorAmount};
use acas_expr::Name;
use acas_symplex::SymplexEngine;

fn run(amount: FactorAmount, text: &str, vars: &[&str]) -> EngineResponse {
    run_default(EngineOp::Factor {
        expr: typed(text),
        amount,
        vars: vars.iter().map(|v| Name::new(*v)).collect(),
    })
}

/// The canonical text of the one result, or the response's debug text.
fn factor(amount: FactorAmount, text: &str, vars: &[&str]) -> String {
    canonical_one(run(amount, text, vars))
}

fn amount(text: &str) -> FactorAmount {
    match text {
        "radical" => FactorAmount::Radical,
        "complex" => FactorAmount::Complex,
        other => panic!("unknown amount {other}"),
    }
}

/// `(amount, vars, input, expected canonical text)` from tests/fixtures/factor_extension.txt
/// (no `vars` column: all variables).
fn golden() -> Vec<(FactorAmount, Vec<String>, String, String)> {
    golden_lines(include_str!("fixtures/factor_extension.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (amt, input) = left.split_once('|').expect("`amount | input`");
            (
                amount(amt.trim()),
                Vec::new(),
                input.trim().to_string(),
                expected,
            )
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (amount, vars, input, expected) in golden() {
        let vars: Vec<&str> = vars.iter().map(String::as_str).collect();
        let got = factor(amount, &input, &vars);
        if got != expected {
            failures.push(format!(
                "{amount:?} | {vars:?} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_covers_both_amounts() {
    let rows = golden();
    for amount in [FactorAmount::Radical, FactorAmount::Complex] {
        assert!(rows.iter().any(|(a, ..)| *a == amount), "{amount:?}");
    }
}

#[test]
fn the_capabilities_list_radical_and_complex() {
    let caps = SymplexEngine::new().capabilities();
    for cap in [
        Capability::Factor(FactorAmount::Radical),
        Capability::Factor(FactorAmount::Complex),
    ] {
        assert!(caps.supports(&cap), "{cap:?}");
    }
}
