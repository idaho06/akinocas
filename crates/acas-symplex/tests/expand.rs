//! Expand (implementation-plan P4.11; derive-reference §2a, §2b check 1, §7;
//! research/phase4-probes.md). Results are compared as canonical text.

use acas_engine::{
    CancelToken, Capability, Engine, EngineOp, EngineOutput, EngineRequest, EngineResponse, OpKind,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run(text: &str, vars: &[&str]) -> EngineResponse {
    let request = EngineRequest {
        op: EngineOp::Expand {
            expr: typed(text),
            vars: vars.iter().map(|v| Name::new(*v)).collect(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

/// The canonical text of the one result, or the response's debug text.
fn expand(text: &str, vars: &[&str]) -> String {
    match run(text, vars) {
        Ok(EngineOutput {
            results,
            note: None,
        }) if results.len() == 1 => print_canonical(&results[0]),
        other => format!("{other:?}"),
    }
}

/// `(vars, input, expected canonical text)` from tests/fixtures/expand.txt.
fn golden() -> Vec<(Vec<String>, String, String)> {
    include_str!("fixtures/expand.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (left, expected) = l.split_once("==>").expect("`… ==> expected`");
            let (vars, input) = left.split_once('|').expect("`vars | input`");
            let vars = vars
                .split(',')
                .map(str::trim)
                .filter(|v| *v != "-")
                .map(String::from)
                .collect();
            (vars, input.trim().to_string(), expected.trim().to_string())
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
