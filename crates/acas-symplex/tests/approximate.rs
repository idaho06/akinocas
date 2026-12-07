//! Approximate (implementation-plan P4.14; ADR 0021 §7; derive-reference §2a, §2b check 2).
//! Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{Capability, Engine, EngineOp, EngineOutput, EngineResponse, OpKind};
use acas_expr::{Decimal, Expr, print_canonical};
use acas_symplex::SymplexEngine;

fn run(text: &str, digits: u32) -> EngineResponse {
    run_default(EngineOp::Approximate {
        expr: typed(text),
        digits,
    })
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
    golden_lines(include_str!("fixtures/approximate.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (digits, input) = left.split_once('|').expect("`digits | input`");
            (
                digits.trim().parse().expect("digits"),
                input.trim().to_string(),
                expected,
            )
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (digits, input, expected) in golden() {
        let got = canonical_one(run(&input, digits));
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

#[test]
fn a_closed_integral_or_sum_is_numeric() {
    // Bound variables are not free: like Derive's approX, the value is computed.
    let approx = |text| print_canonical(&approximate_expr(text, 6));
    assert_eq!(approx("int(t, t, 0, 1)"), "0.5");
    assert_eq!(approx("sum(1/k, k, 1, 3)"), "1.83333");
    assert_eq!(approx("x + int(t, t, 0, 1)"), "x + 0.5");
}

// ADR 0030 §3 (implementation-plan R2a): a result past the decimal cap is "too large", not an
// internal error.

#[test]
fn a_result_past_the_decimal_cap_is_too_large() {
    match run("10^(-200000)", 6) {
        Err(acas_engine::EngineError::TooLarge(_)) => {}
        other => panic!("{other:?}"),
    }
}
