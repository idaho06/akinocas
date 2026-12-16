//! One module per engine operation. [`crate::engine`] dispatches a request
//! to its operation's `run`; `calculus`, `matrix` and `integers` are passes of Simplify's walk,
//! not operations of their own. `lists` and [`iterates`] evaluate the command-valued forms
//! (the list generators, `solve`, `factor`, `expand`) before an operation maps over an
//! expression; `commands` holds `solve` with `factor` and `expand`.

pub(crate) mod approximate;
pub(crate) mod calculus;
pub(crate) mod check;
pub(crate) mod commands;
pub(crate) mod complex;
pub(crate) mod complex_args;
pub(crate) mod expand;
pub(crate) mod factor;
pub(crate) mod inequality;
pub(crate) mod integers;
pub(crate) mod iterates;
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
/// relation and the three parts of a chained relation are mapped, and the entries of a
/// vector and the rows of a matrix are mapped recursively by this same structural map, so
/// a relation inside a vector or matrix is split into its sides exactly like one at the top
/// level. Any other expression goes to `f` whole.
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
        return Ok(Expr::Node(
            head.clone(),
            vec![whole(lhs, f)?, whole(rhs, f)?],
        ));
    }
    // A chained relation maps over its three parts and keeps its head, like a binary relation.
    if let Expr::Node(head @ Head::Chain(_), children) = expr
        && let [lo, mid, hi] = children.as_slice()
    {
        return Ok(Expr::Node(
            head.clone(),
            vec![whole(lo, f)?, whole(mid, f)?, whole(hi, f)?],
        ));
    }
    if let Expr::Node(head @ (Head::Vector | Head::Matrix), children) = expr {
        let children = children
            .iter()
            .map(|child| map_per_side(child, f))
            .collect::<Result<Vec<_>, EngineError>>()?;
        return Ok(Expr::Node(head.clone(), children));
    }
    whole(expr, f)
}

/// Applies `f` to `expr` whole — unless `expr` holds the empty list `[]` somewhere below it:
/// `[]` is a value no symplex conversion can hold (a matrix needs at least one entry, a tree
/// has no vector at all), so such an expression keeps its head and is mapped child by child
/// instead, which maps over the `[]` itself and leaves it unchanged.
fn whole(expr: &Expr, f: &dyn Fn(&Expr) -> Result<Expr, EngineError>) -> Result<Expr, EngineError> {
    if !contains_empty_list(expr) {
        return f(expr);
    }
    let Expr::Node(head, children) = expr else {
        return f(expr);
    };
    let children = children
        .iter()
        .map(|child| map_per_side(child, f))
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(Expr::Node(head.clone(), children))
}

/// Whether `expr` holds the empty list `[]` — a `Vector` node with no children — anywhere.
pub(crate) fn contains_empty_list(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Vector, children) => {
            children.is_empty() || children.iter().any(contains_empty_list)
        }
        Expr::Node(_, children) => children.iter().any(contains_empty_list),
        _ => false,
    }
}
