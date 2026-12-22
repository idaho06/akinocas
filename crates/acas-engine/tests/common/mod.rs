//! Helpers shared by the engine's integration tests: the Simplify request builder and the
//! no-note output. Each test file uses only some of them.
#![allow(dead_code)]

use acas_engine::{EngineOp, EngineOutput, EngineRequest, SimplifyOptions};
use acas_expr::Expr;

/// A Simplify request with an empty environment, default settings and a 1 s time limit.
pub fn simplify(expr: Expr) -> EngineRequest {
    simplify_with(expr, 1000)
}

/// A Simplify request with an empty environment, default settings and the given time limit.
pub fn simplify_with(expr: Expr, time_limit_ms: u64) -> EngineRequest {
    EngineRequest {
        op: EngineOp::Simplify {
            expr,
            options: SimplifyOptions::default(),
        },
        env: Default::default(),
        settings: Default::default(),
        time_limit_ms,
        order: acas_engine::EvalOrder::Whole,
    }
}

/// A successful output with the given results and no note.
pub fn out(results: Vec<Expr>) -> EngineOutput {
    EngineOutput {
        results,
        note: None,
        warning: None,
    }
}

/// The expression the canonical text `text` denotes.
pub fn canon(text: &str) -> Expr {
    acas_expr::parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}
