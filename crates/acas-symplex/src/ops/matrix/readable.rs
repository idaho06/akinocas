//! Whether a matrix function result is short enough to show as an answer.

use acas_expr::names::ROOT_OF;
use acas_expr::{Expr, Head};

/// The most nodes a matrix result may hold to read as an answer: past this a reader cannot
/// take the result in, and Approximate gives its numbers instead.
const MAX_NODES: usize = 400;

/// What the matrix pass does with an exact result that does not read (see [`readable`]): the
/// call stays as typed, or the exact result stands. Approximate values the exact matrix element
/// by element, so its run of the pass applies no limit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TooLong {
    /// The call stays as typed; the warning found in the result later points to Approximate.
    KeepCall,
    /// The exact result stands, however long it is or whatever it holds.
    Exact,
}

/// Whether `result` reads as a matrix answer: it holds no `RootOf`, no `nan` and no name
/// starting with `_` (symplex's own names for values it could not write), and at most
/// [`MAX_NODES`] nodes.
pub(crate) fn readable(result: &Expr) -> bool {
    fn nodes(expr: &Expr) -> usize {
        1 + match expr {
            Expr::Node(_, children) => children.iter().map(nodes).sum(),
            _ => 0,
        }
    }
    nodes(result) <= MAX_NODES
        && !result.any(|node| match node {
            Expr::Sym(name) => name.as_str() == "nan" || name.as_str().starts_with('_'),
            Expr::Node(Head::Fn(name), _) => name.as_str() == ROOT_OF,
            _ => false,
        })
}
