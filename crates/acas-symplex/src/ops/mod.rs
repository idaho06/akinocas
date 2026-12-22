//! One module per engine operation. [`crate::engine`] dispatches a request
//! to its operation's `run`; `calculus`, `matrix` and `integers` are passes of Simplify's walk,
//! not operations of their own. `lists` and [`iterates`] evaluate the command-valued forms
//! (the list generators, `solve`, `factor`, `expand`) before an operation maps over an
//! expression; `commands` holds `solve` with `factor` and `expand`.

pub(crate) mod angle_scale;
pub(crate) mod approximate;
pub(crate) mod calculus;
pub(crate) mod check;
pub(crate) mod commands;
pub(crate) mod complex;
pub(crate) mod complex_args;
pub(crate) mod expand;
pub(crate) mod factor;
pub(crate) mod families;
pub(crate) mod inequality;
pub(crate) mod integers;
pub(crate) mod iterates;
pub(crate) mod lists;
pub(crate) mod matrix;
pub(crate) mod poly_roots;
pub(crate) mod rational;
pub(crate) mod simplify;
pub(crate) mod solve;
pub(crate) mod solve_general;
pub(crate) mod trig;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::{Expr, Head};

/// `expr` with the value of every node the engine's tree cannot hold, children first: the matrix
/// pass on each node and, with `calculus`, the calculus pass before it, which collects its
/// warnings there. Scalar parts keep their form: nothing is simplified, since cancelling a
/// factor changes the solutions of an equation.
pub(crate) fn evaluate_operands(
    expr: &Expr,
    settings: &EvalSettings,
    mut calculus: Option<&mut Vec<String>>,
) -> Result<Expr, EngineError> {
    let Expr::Node(head, children) = expr else {
        return Ok(expr.clone());
    };
    let children = children
        .iter()
        .map(|child| evaluate_operands(child, settings, calculus.as_deref_mut()))
        .collect::<Result<_, _>>()?;
    let mut node = Expr::Node(head.clone(), children);
    if let Some(warnings) = calculus {
        node = calculus::eval(node, settings, warnings)?;
    }
    matrix::eval(node, settings)
}

/// The paired entries of two vectors of one length, or the paired cells, row by row, of two
/// matrices of one shape; `None` for any other pair of expressions.
pub(crate) fn same_shape_cells<'a>(
    lhs: &'a Expr,
    rhs: &'a Expr,
) -> Option<Vec<(&'a Expr, &'a Expr)>> {
    match (lhs, rhs) {
        (Expr::Node(Head::Vector, l), Expr::Node(Head::Vector, r)) if l.len() == r.len() => {
            Some(l.iter().zip(r).collect())
        }
        (Expr::Node(Head::Matrix, l), Expr::Node(Head::Matrix, r)) if l.len() == r.len() => l
            .iter()
            .zip(r)
            .map(|(lrow, rrow)| same_shape_cells(lrow, rrow))
            .collect::<Option<Vec<_>>>()
            .map(|rows| rows.concat()),
        _ => None,
    }
}

/// How a message names the shape of a vector or matrix; `None` for a scalar.
pub(crate) fn shape_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Node(Head::Vector, items) => Some(format!("vector of {}", items.len())),
        Expr::Node(Head::Matrix, rows) => match rows.first() {
            Some(Expr::Node(_, cells)) => Some(format!("{}x{}", rows.len(), cells.len())),
            _ => None,
        },
        _ => None,
    }
}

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
    // A relation keeps the head the user typed and maps over its parts: the two sides of a
    // binary relation, the three parts of a chained one.
    if let Expr::Node(head, children) = expr
        && (head.is_relation() && children.len() == 2
            || matches!(head, Head::Chain(_)) && children.len() == 3)
    {
        let children = children
            .iter()
            .map(|part| whole(part, f))
            .collect::<Result<Vec<_>, EngineError>>()?;
        return Ok(Expr::Node(head.clone(), children));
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

/// Whether any node of `expr`'s tree — `expr` itself included — satisfies `pred`.
pub(crate) fn any_node(expr: &Expr, pred: &impl Fn(&Expr) -> bool) -> bool {
    pred(expr)
        || match expr {
            Expr::Node(_, children) => children.iter().any(|child| any_node(child, pred)),
            _ => false,
        }
}
