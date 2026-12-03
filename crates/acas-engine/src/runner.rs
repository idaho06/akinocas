//! The in-process runner.

use crate::{Engine, EngineRequest, EngineResponse};

/// Runs requests on an engine in the calling thread (tests and Phase 2).
///
/// It **cannot enforce** `time_limit_ms`: a slow engine blocks the caller. Phase 4's process
/// runner enforces limits and cancellation (ADR 0011).
#[derive(Debug)]
pub struct SyncRunner<E: Engine> {
    engine: E,
}

impl<E: Engine> SyncRunner<E> {
    /// A runner that owns this engine.
    pub fn new(engine: E) -> Self {
        let _ = engine;
        todo!()
    }

    /// Runs one request and returns the engine's response.
    pub fn run(&mut self, req: &EngineRequest) -> EngineResponse {
        let _ = req;
        todo!()
    }

    /// The engine, for inspection (for example a [`crate::FakeEngine`]'s requests).
    pub fn engine(&self) -> &E {
        todo!()
    }

    /// Gives the engine back.
    pub fn into_engine(self) -> E {
        todo!()
    }
}
