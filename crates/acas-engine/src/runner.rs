//! The in-process runner.

use crate::{CancelToken, Capabilities, Engine, EngineRequest, EngineResponse};

/// Runs requests on an engine in the calling thread (tests).
///
/// It **cannot enforce** `time_limit_ms`: a slow engine blocks the caller. The process
/// runner enforces limits and cancellation.
#[derive(Debug)]
pub struct SyncRunner<E: Engine> {
    engine: E,
}

impl<E: Engine> SyncRunner<E> {
    /// A runner that owns this engine.
    pub fn new(engine: E) -> Self {
        Self { engine }
    }

    /// Runs one request and returns the engine's response. The cancel token is passed to the
    /// engine.
    pub fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        self.engine.run(req, cancel)
    }

    /// The engine, for inspection (for example a [`crate::FakeEngine`]'s requests).
    pub fn engine(&self) -> &E {
        &self.engine
    }

    /// Gives the engine back.
    pub fn into_engine(self) -> E {
        self.engine
    }
}

impl<E: Engine> Engine for SyncRunner<E> {
    fn capabilities(&self) -> Capabilities {
        self.engine.capabilities()
    }

    fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        SyncRunner::run(self, req, cancel)
    }
}
