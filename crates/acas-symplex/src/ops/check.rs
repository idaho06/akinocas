//! Check (a later step fills it in).

use acas_engine::{Capability, EngineError, EngineResponse, EvalSettings};
use acas_expr::Expr;

/// Decides whether the relation `expr` holds. Not available yet.
pub(crate) fn run(_expr: &Expr, _settings: &EvalSettings) -> EngineResponse {
    Err(EngineError::Unsupported(
        "Check is not available yet".into(),
    ))
}

/// What this operation adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}
