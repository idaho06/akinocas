//! Factor with the amounts raDical and Complex (implementation-plan P4.13; ADR 0024;
//! derive-reference §2b check 10). Results are compared as canonical text.

use acas_engine::{
    CancelToken, Capability, Engine, EngineOp, EngineOutput, EngineRequest, EngineResponse,
    FactorAmount,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run(amount: FactorAmount, text: &str, vars: &[&str]) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Factor {
            expr: typed(text),
            amount,
            vars: vars.iter().map(|v| Name::new(*v)).collect(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

/// The canonical text of the one result, or the response's debug text.
fn factor(amount: FactorAmount, text: &str, vars: &[&str]) -> String {
    match run(amount, text, vars) {
        Ok(EngineOutput {
            results,
            note: None,
        }) if results.len() == 1 => print_canonical(&results[0]),
        other => format!("{other:?}"),
    }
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
    include_str!("fixtures/factor_extension.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (left, expected) = l.split_once("==>").expect("`… ==> expected`");
            let (amt, input) = left.split_once('|').expect("`amount | input`");
            (
                amount(amt.trim()),
                Vec::new(),
                input.trim().to_string(),
                expected.trim().to_string(),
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
