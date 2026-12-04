//! One module per engine operation (implementation-plan P4.1b). `engine.rs` dispatches a request
//! to its operation's `run`; `calculus` and `matrix` are passes of Simplify's walk, not
//! operations of their own.

pub(crate) mod approximate;
pub(crate) mod calculus;
pub(crate) mod check;
pub(crate) mod expand;
pub(crate) mod factor;
pub(crate) mod matrix;
pub(crate) mod simplify;
pub(crate) mod solve;

use acas_engine::EngineError;
use acas_expr::Expr;

/// Applies `f` to both sides of a binary relation, keeping the head the user typed; any other
/// expression goes to `f` whole. This is the side-by-side logic of Simplify (S6 §1): symplex
/// would collapse the whole relation to True/False and lose `<`/`<=`.
pub(crate) fn per_side(
    expr: &Expr,
    f: impl Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    if let Expr::Node(head, children) = expr
        && head.is_relation()
        && let [lhs, rhs] = children.as_slice()
    {
        Ok(Expr::Node(head.clone(), vec![f(lhs)?, f(rhs)?]))
    } else {
        f(expr)
    }
}
