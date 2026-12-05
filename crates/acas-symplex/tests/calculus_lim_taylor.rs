//! Calculus evaluated by Simplify: Limit and Taylor (implementation-plan P4.17b; D20;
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

/// `(input, expected canonical text)` from tests/fixtures/calculus_lim_taylor.txt.
fn golden() -> Vec<(String, String)> {
    golden_lines(include_str!("fixtures/calculus_lim_taylor.txt"))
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
fn an_unevaluated_one_sided_limit_simplifies_to_itself() {
    let once = simplify("lim(sin(1/x), x, 0, right)");
    assert_eq!(simplify(&once), once);
}
