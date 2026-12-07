//! Calculus evaluated by Simplify: Diff and Integrate (implementation-plan P4.17a; D20;
//! derive-reference §7). Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{EngineOp, SimplifyOptions};

fn simplify(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

/// `(input, expected canonical text)` from tests/fixtures/calculus_diff_int.txt.
fn golden() -> Vec<(String, String)> {
    golden_lines(include_str!("fixtures/calculus_diff_int.txt"))
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (input, expected) in golden() {
        let got = simplify(&input);
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 20);
}

#[test]
fn an_unevaluated_integral_simplifies_to_itself() {
    let once = simplify("int(x^x, x)");
    assert_eq!(simplify(&once), once);
}

// ADR 0030 §3 (implementation-plan R2a): Simplify refuses a derivative order above 1000.

#[test]
fn a_derivative_of_order_1000_is_evaluated() {
    assert_eq!(simplify("diff(x^1000, x, 1000)"), simplify("1000!"));
}

#[test]
fn a_derivative_order_above_1000_is_refused() {
    for text in [
        "diff(x^2, x, 1001)",
        "diff(x, x, 4294967295)",
        "diff(x, x, 18446744073709551616)",
    ] {
        match run_default(EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        }) {
            Err(acas_engine::EngineError::Unsupported(message)) => {
                assert!(message.contains("above 1000"), "{text}: {message}");
            }
            other => panic!("{text}: {other:?}"),
        }
    }
}
