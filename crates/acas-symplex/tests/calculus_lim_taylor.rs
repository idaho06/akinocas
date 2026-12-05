//! Calculus evaluated by Simplify: Limit and Taylor (implementation-plan P4.17b; D20;
//! derive-reference §7). Results are compared as canonical text.

use acas_engine::{
    CancelToken, Engine, EngineOp, EngineOutput, EngineRequest, EngineResponse, SimplifyOptions,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run(text: &str) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Simplify {
            expr: typed(text),
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

/// The canonical text of the one result, or the response's debug text.
fn simplify(text: &str) -> String {
    match run(text) {
        Ok(EngineOutput {
            results,
            note: None,
        }) if results.len() == 1 => print_canonical(&results[0]),
        other => format!("{other:?}"),
    }
}

/// `(input, expected canonical text)` from tests/fixtures/calculus_lim_taylor.txt.
fn golden() -> Vec<(String, String)> {
    include_str!("fixtures/calculus_lim_taylor.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (input, expected) = l.split_once("==>").expect("`input ==> expected`");
            (input.trim().to_string(), expected.trim().to_string())
        })
        .collect()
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
