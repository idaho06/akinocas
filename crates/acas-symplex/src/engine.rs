//! The symplex engine (implementation-plan P2.5; S1 §3, S6 §1).

use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineRequest, EngineResponse,
};
use std::collections::BTreeSet;

use crate::{ConvertError, ops};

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
    /// Dispatches the request to its operation's module in [`ops`]. `Simplify` gives one result;
    /// a relation is simplified side by side and keeps the head the user typed (S6 §1). The
    /// definitions, settings and cancel token are not used yet (later steps). Conversion errors
    /// map to `Unsupported` (the engine cannot hold the input) and `Internal` (a malformed
    /// tree).
    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        match &req.op {
            EngineOp::Simplify { expr, options } => ops::simplify::run(expr, options),
            EngineOp::Expand { expr, vars } => ops::expand::run(expr, vars),
            EngineOp::Factor { expr, amount, vars } => ops::factor::run(expr, *amount, vars),
            EngineOp::Approximate { expr, digits } => ops::approximate::run(expr, *digits),
            EngineOp::Solve { expr, vars } => ops::solve::run(expr, vars),
            EngineOp::Check(expr) => ops::check::run(expr),
        }
    }

    /// The union of all eight operation modules' capabilities.
    fn capabilities(&self) -> Capabilities {
        let all = [
            ops::simplify::capabilities(),
            ops::expand::capabilities(),
            ops::factor::capabilities(),
            ops::approximate::capabilities(),
            ops::solve::capabilities(),
            ops::check::capabilities(),
            ops::calculus::capabilities(),
            ops::matrix::capabilities(),
        ];
        Capabilities(all.into_iter().flatten().collect::<BTreeSet<_>>())
    }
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
