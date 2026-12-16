//! A scripted engine worker for the process-runner integration tests. Built only with the
//! `test-worker` feature.
//!
//! It answers `Simplify` of a symbol:
//! - `spin` loops forever;
//! - `panic` panics;
//! - `abort` aborts the process;
//! - `huge` returns a sum of more than 2,000,000 characters;
//! - anything else is echoed back.
//!
//! Its capabilities are `Op(Simplify)` and `Trig(Auto)`, so a test can tell them from a default.

use acas_engine::{
    CancelToken, Capabilities, Capability, Engine, EngineError, EngineOp, EngineOutput,
    EngineRequest, EngineResponse, OpKind, TrigMode, serve,
};
use acas_expr::Expr;
use acas_expr::build::{add, sym};

struct Scripted;

impl Engine for Scripted {
    fn capabilities(&self) -> Capabilities {
        Capabilities(
            [
                Capability::Op(OpKind::Simplify),
                Capability::Trig(TrigMode::Auto),
            ]
            .into_iter()
            .collect(),
        )
    }

    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        let EngineOp::Simplify { expr, .. } = &req.op else {
            return Err(EngineError::Unsupported("only Simplify".into()));
        };
        let result = match expr {
            Expr::Sym(name) if name.as_str() == "spin" => loop {
                std::thread::sleep(std::time::Duration::from_millis(1));
            },
            Expr::Sym(name) if name.as_str() == "panic" => panic!("scripted panic"),
            Expr::Sym(name) if name.as_str() == "abort" => std::process::abort(),
            Expr::Sym(name) if name.as_str() == "huge" => {
                add((0..220_000).map(|i| sym(&format!("x{i}"))).collect())
            }
            other => other.clone(),
        };
        Ok(EngineOutput {
            results: vec![result],
            note: None,
            warning: None,
        })
    }
}

fn main() -> std::io::Result<()> {
    serve(Scripted, std::io::stdin().lock(), std::io::stdout().lock())
}
