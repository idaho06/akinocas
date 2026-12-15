//! One module per engine operation. [`crate::engine`] dispatches a request
//! to its operation's `run`; `calculus`, `matrix` and `integers` are passes of Simplify's walk,
//! not operations of their own.

pub(crate) mod approximate;
pub(crate) mod calculus;
pub(crate) mod check;
pub(crate) mod complex;
pub(crate) mod expand;
pub(crate) mod factor;
pub(crate) mod integers;
pub(crate) mod lists;
pub(crate) mod matrix;
pub(crate) mod poly_roots;
pub(crate) mod rational;
pub(crate) mod simplify;
pub(crate) mod solve;
pub(crate) mod trig;

use acas_engine::EngineError;
use acas_expr::{Expr, Head};

/// Applies `f` side by side wherever a relation sits, so no relation collapses to
/// True/False and every one keeps the head the user typed: both sides of a binary
/// relation are mapped, and the entries of a vector and the rows of a matrix are mapped
/// recursively by this same structural map, so a relation inside a vector or matrix is split
/// into its sides exactly like one at the top level. Any other expression goes to `f` whole.
pub(crate) fn per_side(
    expr: &Expr,
    f: impl Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    map_per_side(expr, &f)
}

/// The recursive worker of [`per_side`], with `f` as a trait object so the recursion does not
/// add a `&` layer to a generic parameter at every level.
fn map_per_side(
    expr: &Expr,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    if let Expr::Node(head, children) = expr
        && head.is_relation()
        && let [lhs, rhs] = children.as_slice()
    {
        Ok(Expr::Node(head.clone(), vec![f(lhs)?, f(rhs)?]))
    } else if let Expr::Node(head @ (Head::Vector | Head::Matrix), children) = expr {
        let children = children
            .iter()
            .map(|child| map_per_side(child, f))
            .collect::<Result<Vec<_>, EngineError>>()?;
        Ok(Expr::Node(head.clone(), children))
    } else {
        f(expr)
    }
}
