//! The engine trait.

use crate::{EngineRequest, EngineResponse};

/// A computer algebra backend. Phase 4 adds a cancel token and `capabilities()`.
pub trait Engine: Send {
    /// Runs one request to completion.
    fn run(&mut self, req: &EngineRequest) -> EngineResponse;
}
