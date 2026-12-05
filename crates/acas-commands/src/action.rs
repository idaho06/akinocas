//! What the UI (or the effect runtime) tells `update()`.

use acas_engine::EngineResponse;

use crate::effect::JobId;
use crate::spec::CommandId;

/// One input to [`crate::update`].
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Run a command with its default arguments (forms arrive in P6.2).
    Run(CommandId),
    /// An engine job finished (ADR 0026 §3).
    EngineDone(JobId, EngineResponse),
    /// An engine job could not run because there is no engine (the worker could not start);
    /// the text says why.
    EngineUnavailable(JobId, String),
}
