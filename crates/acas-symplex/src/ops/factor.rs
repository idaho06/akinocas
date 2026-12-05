//! Factor (a later step fills it in).

use acas_engine::{Capability, EngineError, EngineResponse, EvalSettings, FactorAmount};
use acas_expr::{Expr, Name};

/// Factors `expr` as far as `amount`, with respect to `vars` (empty means all). Not available
/// yet.
pub(crate) fn run(
    _expr: &Expr,
    _amount: FactorAmount,
    _vars: &[Name],
    _settings: &EvalSettings,
) -> EngineResponse {
    Err(EngineError::Unsupported(
        "Factor is not available yet".into(),
    ))
}

/// What this operation adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}
