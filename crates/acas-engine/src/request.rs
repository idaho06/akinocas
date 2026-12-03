//! Requests and responses. Both serialize with serde; every [`Expr`] inside is stored as its
//! canonical text (architecture.md §4.3).

use acas_expr::Expr;
use serde::{Deserialize, Serialize};

/// One engine operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineOp {
    /// Simplify an expression (a relation is simplified side by side).
    Simplify(Expr),
}

/// A request to the engine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineRequest {
    /// What to do.
    pub op: EngineOp,
    /// The time limit in milliseconds. Only a process runner can enforce it (Phase 4).
    pub time_limit_ms: u64,
}

/// Why the engine gave no result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum EngineError {
    /// The engine cannot handle this input or operation.
    #[error("unsupported: {0}")]
    Unsupported(String),
    /// The time limit ran out.
    #[error("time limit exceeded")]
    Timeout,
    /// The user cancelled the job.
    #[error("cancelled")]
    Cancelled,
    /// A mathematical error, for example division by zero.
    #[error("math error: {0}")]
    Math(String),
    /// A bug or a crash in the engine.
    #[error("internal engine error: {0}")]
    Internal(String),
}

/// The engine's answer: one or more result expressions, or an error.
pub type EngineResponse = Result<Vec<Expr>, EngineError>;
