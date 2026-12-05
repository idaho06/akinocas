//! Expand (a later step fills it in).

use acas_engine::{Capability, EngineError, EngineResponse, EvalSettings};
use acas_expr::{Expr, Name};

/// Expands `expr` with respect to `vars` (empty means all). Not available yet.
pub(crate) fn run(_expr: &Expr, _vars: &[Name], _settings: &EvalSettings) -> EngineResponse {
    Err(EngineError::Unsupported(
        "Expand is not available yet".into(),
    ))
}

/// What this operation adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}
