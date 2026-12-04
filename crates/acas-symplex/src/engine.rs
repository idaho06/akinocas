//! The symplex engine (implementation-plan P2.5; S1 §3, S6 §1).

use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse,
};
use acas_expr::Expr;
use symplex::context::Context;

use crate::{ConvertError, from_tree, present, to_tree};

/// The symplex computer algebra engine.
///
/// Each request runs in a fresh symplex context. Our AST is converted with [`crate::to_tree`],
/// computed, converted back with [`crate::from_tree`] and shown with [`crate::present`].
#[derive(Debug, Default)]
pub struct SymplexEngine;

impl SymplexEngine {
    /// A new engine.
    pub fn new() -> Self {
        Self
    }
}

impl Engine for SymplexEngine {
    /// `Simplify` gives one result. A relation is simplified side by side and keeps the head the
    /// user typed (S6 §1). Conversion errors map to `Unsupported` (the engine cannot hold the
    /// input) and `Internal` (a malformed tree).
    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        match &req.op {
            EngineOp::Simplify { expr, .. } => Ok(EngineOutput {
                results: vec![simplify(expr)?],
                note: None,
            }),
            _ => todo!("P4.1b: dispatch to ops::<op>::run"),
        }
    }

    /// The union of each operation module's capabilities.
    fn capabilities(&self) -> Capabilities {
        todo!("P4.1b")
    }
}

/// Simplifies one expression. A binary relation is simplified side by side — symplex would
/// collapse the whole relation to True/False and lose `<`/`<=` — and rebuilt with the head the
/// user typed.
fn simplify(expr: &Expr) -> Result<Expr, EngineError> {
    if let Expr::Node(head, children) = expr
        && head.is_relation()
        && let [lhs, rhs] = children.as_slice()
    {
        Ok(Expr::Node(
            head.clone(),
            vec![simplify_one(lhs)?, simplify_one(rhs)?],
        ))
    } else {
        simplify_one(expr)
    }
}

/// Simplifies one non-relation expression in a fresh symplex context: convert, simplify, convert
/// back, present. The time limit is not enforced here (only a process runner can, Phase 4).
fn simplify_one(expr: &Expr) -> Result<Expr, EngineError> {
    let ctx = Context::new();
    let tree = to_tree(expr)?;
    let simplified = ctx.from_tree(&tree).simplify().to_tree();
    let expr = from_tree(&simplified)?;
    Ok(present(expr))
}

impl From<ConvertError> for EngineError {
    /// Maps a conversion error to an engine error: `Unsupported` stays `Unsupported` (the engine
    /// cannot hold the input), a malformed tree is `Internal` (a bug in our conversion).
    fn from(error: ConvertError) -> Self {
        match error {
            ConvertError::Unsupported(message) => EngineError::Unsupported(message),
            ConvertError::Malformed(message) => EngineError::Internal(message),
        }
    }
}
