//! Calculus evaluated by Simplify: Sum and Product (implementation-plan P4.17c; D20;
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

/// `(input, expected canonical text)` from tests/fixtures/calculus_sum_prod.txt.
fn golden() -> Vec<(String, String)> {
    golden_lines(include_str!("fixtures/calculus_sum_prod.txt"))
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
    assert!(golden().len() >= 14);
}

#[test]
fn an_unevaluated_sum_simplifies_to_itself() {
    let once = simplify("sum(k^k, k, 1, n)");
    assert_eq!(simplify(&once), once);
}
