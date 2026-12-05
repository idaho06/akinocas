//! Solve (a later step fills it in).

use acas_engine::{Capability, EngineError, EngineResponse, EvalSettings};
use acas_expr::{Expr, Name};

/// Solves `expr` (an equation, an expression as `= 0`, or a vector of equations) for `vars`
/// (empty means the only free variable). Not available yet.
pub(crate) fn run(_expr: &Expr, _vars: &[Name], _settings: &EvalSettings) -> EngineResponse {
    Err(EngineError::Unsupported(
        "Solve is not available yet".into(),
    ))
}

/// What this operation adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}
