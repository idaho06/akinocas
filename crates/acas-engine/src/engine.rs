//! The engine trait.

use crate::{CancelToken, Capabilities, EngineRequest, EngineResponse};

/// A computer algebra backend.
pub trait Engine: Send {
    /// What this engine can do. The forms offer only these options (ADR 0019).
    fn capabilities(&self) -> Capabilities;

    /// Runs one request to completion, or until `cancel` is set (an engine may check it, a
    /// process runner always does).
    fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse;
}
