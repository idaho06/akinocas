//! The capability table (implementation-plan P4.20; ADR 0019, 0020 item 4): the symplex engine
//! lists exactly what Phase 4 delivered, and every listed capability works on a real request.
//! The forms (Phase 6) offer only listed options; the worker announces the same table
//! (crates/acas-app/tests/worker.rs).

use acas_engine::{
    Branch, CancelToken, Capabilities, Capability, Engine, EngineOp, EngineRequest, EngineResponse,
    FactorAmount, LogMode, OpKind, SimplifyOptions, TrigMode,
};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name};
use acas_symplex::SymplexEngine;

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn run(op: EngineOp) -> EngineResponse {
    let request = EngineRequest {
        op,
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms: 30_000,
    };
    SymplexEngine::new().run(&request, &CancelToken::new())
}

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
    // Every operation and every option of ADR 0019 / 0024 is delivered by the end of Phase 4.
    assert_eq!(SymplexEngine::new().capabilities(), Capabilities::all());
}

#[test]
fn every_listed_capability_runs() {
    let caps = SymplexEngine::new().capabilities();
    for cap in &caps.0 {
        let op = request_for(cap);
        let response = run(op.clone());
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
