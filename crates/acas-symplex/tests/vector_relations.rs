//! Relations inside vectors are worked on side by side, like a relation at the top
//! (implementation-plan P5.0b, Phase 4 follow-up 1; ADR 0025; S6 §1): no entry collapses to
//! `true`/`false`, and each keeps the head the user typed. Results are compared as canonical
//! text.

mod common;
use common::*;

use acas_engine::{EngineOp, FactorAmount, SimplifyOptions};

fn simplify(text: &str) -> String {
    canonical_one(run_default(EngineOp::Simplify {
        expr: typed(text),
        options: SimplifyOptions::default(),
    }))
}

#[test]
fn simplify_keeps_both_equations_of_a_system() {
    assert_eq!(simplify("[x = 1 + 1, y = 2*1]"), "[x = 2, y = 2]");
}

#[test]
fn simplify_keeps_a_true_equation_inside_a_vector() {
    assert_eq!(simplify("[38*42 = 1596, x = 1]"), "[1596 = 1596, x = 1]");
}

#[test]
fn simplify_keeps_the_typed_heads_inside_a_vector() {
    assert_eq!(simplify("[x < 2 + 1, y >= 1 + 1]"), "[x < 3, y >= 2]");
}

#[test]
fn simplify_works_on_a_mixed_vector() {
    assert_eq!(simplify("[1 + 1 = 2, 3 + 4]"), "[2 = 2, 7]");
}

#[test]
fn expand_keeps_both_sides_inside_a_vector() {
    assert_eq!(
        canonical_one(run_default(EngineOp::Expand {
            expr: typed("[(x + 1)^2 = (x + 1)^2]"),
            vars: vec![],
        })),
        "[x^2 + 2*x + 1 = x^2 + 2*x + 1]"
    );
}

#[test]
fn factor_keeps_both_sides_inside_a_vector() {
    assert_eq!(
        canonical_one(run_default(EngineOp::Factor {
            expr: typed("[x^2 - 1 = x^2 - 1]"),
            amount: FactorAmount::Rational,
            vars: vec![],
        })),
        "[(x + 1)*(x - 1) = (x + 1)*(x - 1)]"
    );
}

#[test]
fn approximate_keeps_both_sides_inside_a_vector() {
    assert_eq!(
        canonical_one(run_default(EngineOp::Approximate {
            expr: typed("[x = 1/4, 1/2 = 1/2]"),
            digits: 6,
        })),
        "[x = 0.25, 0.5 = 0.5]"
    );
}
