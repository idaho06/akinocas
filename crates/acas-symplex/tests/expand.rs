//! Expand (implementation-plan P4.11; derive-reference §2a, §2b check 1, §7;
//! research/phase4-probes.md). Results are compared as canonical text.

mod common;
use common::*;

use acas_engine::{Capability, Engine, EngineOp, EngineResponse, OpKind};
use acas_expr::Name;
use acas_symplex::SymplexEngine;

fn run(text: &str, vars: &[&str]) -> EngineResponse {
    run_default(EngineOp::Expand {
        expr: typed(text),
        vars: vars.iter().map(|v| Name::new(*v)).collect(),
    })
}

/// The canonical text of the one result, or the response's debug text.
fn expand(text: &str, vars: &[&str]) -> String {
    canonical_one(run(text, vars))
}

/// `(vars, input, expected canonical text)` from tests/fixtures/expand.txt.
fn golden() -> Vec<(Vec<String>, String, String)> {
    golden_lines(include_str!("fixtures/expand.txt"))
        .into_iter()
        .map(|(left, expected)| {
            let (vars, input) = left.split_once('|').expect("`vars | input`");
            let vars = vars
                .split(',')
                .map(str::trim)
                .filter(|v| *v != "-")
                .map(String::from)
                .collect();
            (vars, input.trim().to_string(), expected)
        })
        .collect()
}

#[test]
fn golden_results() {
    let mut failures = Vec::new();
    for (vars, input, expected) in golden() {
        let vars: Vec<&str> = vars.iter().map(String::as_str).collect();
        let got = expand(&input, &vars);
        if got != expected {
            failures.push(format!(
                "{vars:?} | {input}: expected {expected}, got {got}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 15);
}

#[test]
fn chosen_variables_do_not_limit_the_expansion() {
    // symplex has no "expand with respect to" call (phase4-probes.md, P4.11): the variables only
    // choose the variable of partial fractions.
    assert_eq!(
        expand("(a + b)^2*(x + 1)", &["x"]),
        expand("(a + b)^2*(x + 1)", &[])
    );
}

#[test]
fn expand_is_idempotent_on_polynomials() {
    let once = expand("(x + y + 1)^2", &[]);
    assert_eq!(expand(&once, &[]), once);
}

#[test]
fn the_capabilities_list_expand() {
    assert!(
        SymplexEngine::new()
            .capabilities()
            .supports(&Capability::Op(OpKind::Expand))
    );
}
