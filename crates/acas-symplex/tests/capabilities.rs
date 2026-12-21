//! The capability table: every listed capability works on a real request, and only
//! listed options are offered.

mod common;
use common::*;

use acas_engine::{
    Branch, Capabilities, Capability, Engine, EngineOp, FactorAmount, LogMode, OpKind,
    SimplifyOptions, TrigMode,
};
use acas_expr::Name;
use acas_symplex::SymplexEngine;
use insta::assert_snapshot;

fn simplify_with(text: &str, options: SimplifyOptions) -> EngineOp {
    EngineOp::Simplify {
        expr: typed(text),
        options,
    }
}

/// One request that exercises `cap` (a fixture row of its own step).
fn request_for(cap: &Capability) -> EngineOp {
    let default = SimplifyOptions::default();
    match cap {
        Capability::Op(OpKind::Simplify) => simplify_with("(x^2 - 1)/(x - 1)", default),
        Capability::Op(OpKind::Expand) => EngineOp::Expand {
            expr: typed("(x + 1)^2"),
            vars: vec![],
        },
        Capability::Op(OpKind::Factor) => EngineOp::Factor {
            expr: typed("x^2 - 1"),
            amount: FactorAmount::default(),
            vars: vec![],
        },
        Capability::Op(OpKind::Approximate) => EngineOp::Approximate {
            expr: typed("sqrt(2)"),
            digits: 6,
        },
        Capability::Op(OpKind::Solve) => EngineOp::Solve {
            expr: typed("x^2 = 4"),
            vars: vec![Name::new("x")],
        },
        Capability::Op(OpKind::SolveGeneral) => EngineOp::SolveGeneral {
            expr: typed("sin(x) = 1/2"),
            var: Some(Name::new("x")),
            interval: None,
        },
        Capability::Op(OpKind::Check) => EngineOp::Check(typed("38*42 = 1596")),
        Capability::Trig(trig) => simplify_with(
            "sin(2*x)",
            SimplifyOptions {
                trig: *trig,
                ..default
            },
        ),
        Capability::Log(log) => simplify_with(
            "ln(x^2)",
            SimplifyOptions {
                log: *log,
                ..default
            },
        ),
        Capability::Branch(branch) => simplify_with(
            "(-8)^(1/3) + sqrt(x^2)",
            SimplifyOptions {
                branch: *branch,
                ..default
            },
        ),
        Capability::Factor(amount) => EngineOp::Factor {
            expr: typed("x^4 - 4"),
            amount: *amount,
            vars: vec![],
        },
    }
}

#[test]
fn the_table_is_everything_phase_4_delivered() {
    // Every operation and every option is delivered.
    assert_eq!(SymplexEngine::new().capabilities(), Capabilities::all());
}

#[test]
fn every_listed_capability_runs() {
    let caps = SymplexEngine::new().capabilities();
    for cap in &caps.0 {
        let op = request_for(cap);
        let response = run_default(op.clone());
        assert!(response.is_ok(), "{cap:?}: {op:?} → {response:?}");
    }
}

#[test]
fn every_option_value_is_listed() {
    // A guard for later edits: removing an option from an op module must be deliberate.
    let caps = SymplexEngine::new().capabilities();
    for cap in [
        Capability::Trig(TrigMode::Collect),
        Capability::Log(LogMode::Expand),
        Capability::Branch(Branch::Any),
        Capability::Factor(FactorAmount::Complex),
    ] {
        assert!(caps.supports(&cap), "{cap:?}");
    }
}

#[test]
fn the_capability_table() {
    let caps = SymplexEngine::new().capabilities();
    let lines: Vec<String> = caps.0.iter().map(|cap| format!("{cap:?}")).collect();
    assert_snapshot!(lines.join("\n"), @"
    Op(Simplify)
    Op(Expand)
    Op(Factor)
    Op(Approximate)
    Op(Solve)
    Op(SolveGeneral)
    Op(Check)
    Trig(Auto)
    Trig(Collect)
    Trig(Expand)
    Log(Auto)
    Log(Collect)
    Log(Expand)
    Branch(Principal)
    Branch(Real)
    Branch(Any)
    Factor(Trivial)
    Factor(Squarefree)
    Factor(Rational)
    Factor(Radical)
    Factor(Complex)
    ");
}
