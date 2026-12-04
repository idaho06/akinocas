//! The symplex engine: Simplify (implementation-plan P2.5, P4.1b; S1 §3, S6 §1).

use acas_engine::{
    Branch, CancelToken, Capabilities, Capability, Engine, EngineError, EngineOp, EngineOutput,
    EngineRequest, FactorAmount, LogMode, OpKind, SimplifyOptions, SyncRunner, TrigMode,
};
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Head, print_canonical};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn request_for(op: EngineOp) -> EngineRequest {
    EngineRequest {
        op,
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 10_000,
    }
}

fn request(expr: Expr) -> EngineRequest {
    request_for(EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    })
}

fn run(op: EngineOp) -> Result<EngineOutput, EngineError> {
    SymplexEngine::new().run(&request_for(op), &CancelToken::new())
}

fn simplify(expr: Expr) -> Result<Vec<Expr>, EngineError> {
    SymplexEngine::new()
        .run(&request(expr), &CancelToken::new())
        .map(|out| out.results)
}

fn one(results: Vec<Expr>) -> EngineOutput {
    EngineOutput {
        results,
        note: None,
    }
}

fn simplify_one(expr: Expr) -> Expr {
    let mut out = simplify(expr.clone()).unwrap_or_else(|e| panic!("{expr:?}: {e}"));
    assert_eq!(out.len(), 1, "Simplify gives one result");
    out.remove(0)
}

/// `(input, expected canonical text)` from tests/fixtures/simplify.txt.
fn golden() -> Vec<(String, String)> {
    let text = include_str!("fixtures/simplify.txt");
    text.lines()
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
        let got = print_canonical(&simplify_one(typed(&input)));
        if got != expected {
            failures.push(format!("{input}: expected {expected}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_golden_file_is_not_empty() {
    assert!(golden().len() >= 30);
}

#[test]
fn simplify_is_idempotent_on_the_golden_results() {
    for (input, _) in golden() {
        let once = simplify_one(typed(&input));
        let twice = simplify_one(once.clone());
        assert_eq!(print_canonical(&twice), print_canonical(&once), "{input}");
    }
}

// ---------------------------------------------------------------- relations (S6 §1)

#[test]
fn a_relation_is_simplified_side_by_side() {
    // The whole relation in symplex would collapse to True; we keep both sides.
    let out = simplify_one(typed("38*42 = 1596"));
    assert_eq!(out, eq(int(1596), int(1596)));
}

#[test]
fn a_relation_keeps_its_typed_head() {
    // symplex has no Lt/Le; side-by-side simplification keeps them.
    for (text, head) in [
        ("x < 2 + 1", Head::Lt),
        ("x <= 2 + 1", Head::Le),
        ("x > 2 + 1", Head::Gt),
        ("x >= 2 + 1", Head::Ge),
        ("x /= 2 + 1", Head::Ne),
        ("x = 2 + 1", Head::Eq),
    ] {
        let out = simplify_one(typed(text));
        assert_eq!(out, node(head, vec![sym("x"), int(3)]), "{text}");
    }
}

// ---------------------------------------------------------------- errors

#[test]
fn vectors_are_unsupported() {
    assert!(matches!(
        simplify(vector(vec![int(1), int(2)])),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn definitions_are_unsupported() {
    assert!(matches!(
        simplify(define(sym("a"), int(1))),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn a_malformed_tree_is_an_internal_error() {
    assert!(matches!(
        simplify(node(Head::Pow, vec![sym("x")])),
        Err(EngineError::Internal(_))
    ));
}

// ---------------------------------------------------------------- engine plumbing

#[test]
fn runs_through_the_sync_runner() {
    let mut runner = SyncRunner::new(SymplexEngine::new());
    assert_eq!(
        runner.run(&request(typed("x + x")), &CancelToken::new()),
        Ok(one(vec![mul(vec![int(2), sym("x")])]))
    );
}

#[test]
fn one_engine_serves_many_requests() {
    let mut engine = SymplexEngine::new();
    for _ in 0..3 {
        assert_eq!(
            engine.run(&request(typed("x - x")), &CancelToken::new()),
            Ok(one(vec![int(0)]))
        );
    }
}

#[test]
fn is_an_engine_object() {
    let mut engine: Box<dyn Engine> = Box::new(SymplexEngine::new());
    assert_eq!(
        engine.run(&request(typed("2 + 3")), &CancelToken::new()),
        Ok(one(vec![int(5)]))
    );
}

#[test]
fn simplify_gives_no_note() {
    assert_eq!(
        run(EngineOp::Simplify {
            expr: typed("x + x"),
            options: SimplifyOptions::default(),
        })
        .map(|out| out.note),
        Ok(None)
    );
}

// ---------------------------------------------------------------- capabilities (P4.1b)

#[test]
fn capabilities_are_simplify_with_default_options() {
    let expected = Capabilities(
        [
            Capability::Op(OpKind::Simplify),
            Capability::Trig(TrigMode::Auto),
            Capability::Log(LogMode::Auto),
            Capability::Branch(Branch::Principal),
        ]
        .into_iter()
        .collect(),
    );
    assert_eq!(SymplexEngine::new().capabilities(), expected);
}

#[test]
fn the_other_operations_are_unsupported_for_now() {
    let x = typed("x^2 - 1");
    let ops = [
        EngineOp::Expand {
            expr: x.clone(),
            vars: vec![],
        },
        EngineOp::Factor {
            expr: x.clone(),
            amount: FactorAmount::Rational,
            vars: vec![],
        },
        EngineOp::Approximate {
            expr: x.clone(),
            digits: 6,
        },
        EngineOp::Solve {
            expr: x.clone(),
            vars: vec![],
        },
        EngineOp::Check(typed("x = x")),
    ];
    for op in ops {
        assert!(
            matches!(run(op.clone()), Err(EngineError::Unsupported(_))),
            "{op:?}"
        );
    }
}

#[test]
fn simplify_options_outside_the_capabilities_are_unsupported() {
    let options = [
        SimplifyOptions {
            trig: TrigMode::Expand,
            ..SimplifyOptions::default()
        },
        SimplifyOptions {
            trig: TrigMode::Collect,
            ..SimplifyOptions::default()
        },
        SimplifyOptions {
            log: LogMode::Expand,
            ..SimplifyOptions::default()
        },
        SimplifyOptions {
            log: LogMode::Collect,
            ..SimplifyOptions::default()
        },
        SimplifyOptions {
            branch: Branch::Real,
            ..SimplifyOptions::default()
        },
        SimplifyOptions {
            branch: Branch::Any,
            ..SimplifyOptions::default()
        },
    ];
    for options in options {
        assert!(
            matches!(
                run(EngineOp::Simplify {
                    expr: typed("x + x"),
                    options,
                }),
                Err(EngineError::Unsupported(_))
            ),
            "{options:?}"
        );
    }
}
