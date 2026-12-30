//! Calculus evaluated by Simplify: Limit and Taylor. Results are compared as canonical
//! text.

mod common;
use common::*;

use acas_engine::{EngineOp, EvalSettings, SimplifyOptions};

fn simplify(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

/// `(input, expected canonical text)`.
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

#[test]
fn a_limit_through_a_possible_pole_carries_its_condition() {
    let text = "lim(gamma(k + x), x, 0)";
    let limit = |assumptions: &[&str]| {
        canonical_one(run(
            EngineOp::Simplify {
                expr: typed(text),
                options: SimplifyOptions::default(),
            },
            declared(EvalSettings::default(), assumptions),
        ))
    };
    assert_eq!(limit(&["k integer"]), "piecewise(gamma(k), k > 0)");
    assert_eq!(limit(&["k > 0"]), "gamma(k)");
}
