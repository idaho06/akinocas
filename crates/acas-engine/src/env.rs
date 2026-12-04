//! The definitions an engine request carries (derive-reference §6).

use crate::EngineError;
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

impl Env {
    /// The most nested expansions [`Env::expand`] follows before it gives up.
    pub const MAX_DEPTH: usize = 64;

    /// `expr` with every definition expanded (derive-reference §6; S1 §5; implementation-plan
    /// P4.7). The result is not simplified.
    ///
    /// - A defined variable is replaced by its value, again and again until no defined name is
    ///   left: with `a := b + 1` and `b := 2`, `a·b` becomes `(2 + 1)·2`.
    /// - A call `f(args)` whose arity matches a definition `f(params) := body` becomes `body`
    ///   with the parameters replaced by the arguments simultaneously
    ///   ([`acas_expr::substitute`]), and is then expanded further. A call with another arity,
    ///   or of an undefined function, stays as it is (its arguments are expanded).
    /// - Bound variables follow [`acas_expr::substitute`]: inside the body of `Diff`,
    ///   `Integral`, `Limit`, `Sum`, `Product` or `Taylor`, the bound variable is not expanded
    ///   even when it is defined; bounds, points and orders are.
    /// - A name met again while its own expansion is in progress (`a := a + 1`, or `a := b`,
    ///   `b := a`), or more than [`Env::MAX_DEPTH`] nested expansions, is
    ///   `EngineError::Math("recursive definition of <name>")`.
    pub fn expand(&self, expr: &Expr) -> Result<Expr, EngineError> {
        let _ = expr;
        todo!("P4.7")
    }
}
