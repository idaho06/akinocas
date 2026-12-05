//! Approximate (implementation-plan P4.14; ADR 0021 §7; derive-reference §2a, §2b check 2).
//! Results are compared as canonical text.

use acas_engine::{
    CancelToken, Capability, Engine, EngineOp, EngineOutput, EngineRequest, EngineResponse, OpKind,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Decimal, Expr, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run(text: &str, digits: u32) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Approximate {
            expr: typed(text),
            digits,
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

/// The one result, or a panic with the response.
fn approximate_expr(text: &str, digits: u32) -> Expr {
    match run(text, digits) {
        Ok(EngineOutput {
            mut results,
            note: None,
        }) if results.len() == 1 => results.remove(0),
        other => panic!("{text}: {other:?}"),
    }
}

/// `(digits, input, expected canonical text)` from tests/fixtures/approximate.txt.
fn golden() -> Vec<(u32, String, String)> {
    include_str!("fixtures/approximate.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (left, expected) = l.split_once("==>").expect("`… ==> expected`");
            let (digits, input) = left.split_once('|').expect("`digits | input`");
            (
                digits.trim().parse().expect("digits"),
                input.trim().to_string(),
                expected.trim().to_string(),
            )
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (digits, input, expected) in golden() {
        let got = match run(&input, digits) {
            Ok(EngineOutput {
                results,
                note: None,
            }) if results.len() == 1 => print_canonical(&results[0]),
            other => format!("{other:?}"),
        };
        if got != expected {
            failures.push(format!(
                "{digits} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 20);
}

#[test]
fn the_result_is_a_decimal_node() {
    assert_eq!(
        approximate_expr("sqrt(2)", 6),
        Expr::Decimal(Decimal {
            mantissa: 141421.into(),
            exp10: -5,
        })
    );
}

#[test]
fn approximating_twice_changes_nothing() {
    let once = approximate_expr("sin(x) + pi*x", 6);
    let twice = approximate_expr(&print_canonical(&once), 6);
    assert_eq!(twice, once);
}

#[test]
fn the_capabilities_list_approximate() {
    assert!(
        SymplexEngine::new()
            .capabilities()
            .supports(&Capability::Op(OpKind::Approximate))
    );
}
