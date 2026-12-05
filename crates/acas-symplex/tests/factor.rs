//! Factor with the amounts Trivial, Squarefree and Rational (implementation-plan P4.12;
//! ADR 0019; S6 §4; derive-reference §7). Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{Capability, Engine, EngineOp, EngineResponse, FactorAmount, OpKind};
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
        "trivial" => FactorAmount::Trivial,
        "squarefree" => FactorAmount::Squarefree,
        "rational" => FactorAmount::Rational,
        other => panic!("unknown amount {other}"),
    }
}

/// `(amount, vars, input, expected canonical text)` from tests/fixtures/factor.txt.
fn golden() -> Vec<(FactorAmount, Vec<String>, String, String)> {
    golden_lines(include_str!("fixtures/factor.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let parts: Vec<&str> = left.split('|').map(str::trim).collect();
            let [amt, vars, input] = parts.as_slice() else {
                panic!("`amount | vars | input`: {left}")
            };
            let vars = vars
                .split(',')
                .map(str::trim)
                .filter(|v| *v != "-")
                .map(String::from)
                .collect();
            (amount(amt), vars, input.to_string(), expected)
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
fn the_golden_file_covers_every_amount() {
    let rows = golden();
    for amount in [
        FactorAmount::Trivial,
        FactorAmount::Squarefree,
        FactorAmount::Rational,
    ] {
        assert!(rows.iter().any(|(a, ..)| *a == amount), "{amount:?}");
    }
}

#[test]
fn integer_factors_use_symplex_factorint() {
    // Pins the public path the implementation relies on.
    let factors = symplex::ntheory::factorint(360);
    let pairs: Vec<(String, u32)> = factors.iter().map(|(p, m)| (p.to_string(), *m)).collect();
    assert_eq!(
        pairs,
        vec![("2".into(), 3), ("3".into(), 2), ("5".into(), 1)]
    );
}

#[test]
fn the_capabilities_list_the_three_amounts() {
    let caps = SymplexEngine::new().capabilities();
    for cap in [
        Capability::Op(OpKind::Factor),
        Capability::Factor(FactorAmount::Trivial),
        Capability::Factor(FactorAmount::Squarefree),
        Capability::Factor(FactorAmount::Rational),
    ] {
        assert!(caps.supports(&cap), "{cap:?}");
    }
}
