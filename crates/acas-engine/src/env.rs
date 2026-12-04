//! The definitions an engine request carries (derive-reference §6).

use acas_expr::Expr;
use serde::{Deserialize, Serialize};

/// One definition: `target := value`, where the target is a name or a call `f(x, y)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvDef {
    /// The defined name or call.
    pub target: Expr,
    /// The value.
    pub value: Expr,
}

/// The definitions in force, at most one per name (the session already applies "later wins").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Env {
    /// The definitions.
    pub defs: Vec<EnvDef>,
}
