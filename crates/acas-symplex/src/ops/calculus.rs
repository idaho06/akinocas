//! The calculus pass of Simplify's walk (`Diff`, `Integral`, `Limit`, …).

use acas_engine::{Capability, EngineError, EvalSettings};
use acas_expr::Expr;

/// Evaluates the calculus nodes of `expr`. For now it returns `expr` unchanged; a later step
/// fills it in.
pub(crate) fn eval(expr: Expr, _settings: &EvalSettings) -> Result<Expr, EngineError> {
    Ok(expr)
}

/// What this pass adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}
