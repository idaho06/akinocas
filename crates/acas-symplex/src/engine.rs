//! The symplex engine (implementation-plan P2.5; S1 §3, S6 §1).

use acas_engine::{Engine, EngineRequest, EngineResponse};

/// The symplex computer algebra engine.
///
/// Each request runs in a fresh symplex context. Our AST is converted with [`crate::to_tree`],
/// computed, converted back with [`crate::from_tree`] and shown with [`crate::present`].
#[derive(Debug, Default)]
pub struct SymplexEngine;

impl SymplexEngine {
    /// A new engine.
    pub fn new() -> Self {
        todo!()
    }
}

impl Engine for SymplexEngine {
    /// `Simplify` gives one result. A relation is simplified side by side and keeps the head the
    /// user typed (S6 §1). Conversion errors map to `Unsupported` (the engine cannot hold the
    /// input) and `Internal` (a malformed tree).
    fn run(&mut self, req: &EngineRequest) -> EngineResponse {
        let _ = req;
        todo!()
    }
}
