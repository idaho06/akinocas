//! Approximate (a later step fills it in).

use acas_engine::{Capability, EngineError, EngineResponse, EvalSettings};
use acas_expr::Expr;

/// Approximates `expr` to `digits` significant digits. Not available yet.
pub(crate) fn run(_expr: &Expr, _digits: u32, _settings: &EvalSettings) -> EngineResponse {
    Err(EngineError::Unsupported(
        "Approximate is not available yet".into(),
    ))
}

/// What this operation adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}
