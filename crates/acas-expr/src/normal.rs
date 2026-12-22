//! The normal-form check.

use crate::ast::{Expr, Head, declare_parts, range_interval};
use crate::names::{
    CONSTANTS, DECLARATION_DOMAINS, DECLARATION_INTERVALS, DECLARATION_RANGE, LIMIT_DIRECTIONS,
    TRANSPOSE_FUNCTION, canonical_constant, canonical_function, greek_letter_name,
    is_builtin_function, is_calculus_function, is_if_function,
};
use crate::relation::is_relation_or_chain;
use num_bigint::Sign;

/// Whether `expr` is in normal form: the six rules listed in the [`crate::ast`] module docs,
/// checked at every node of the tree — and a function or call name that the parser maps back
/// to the same head, so that the printed text reparses to the same node.
pub fn is_normal_form(expr: &Expr) -> bool {
    match expr {
        // Rule 1: no negative literals.
        Expr::Int(n) => n.sign() != Sign::Minus,
        Expr::Decimal(d) => d.mantissa.sign() != Sign::Minus,
        // Rule 6: rationals only come from the engine.
        Expr::Rational(_) => false,
        Expr::Sym(_) => true,
        Expr::Node(head, children) => {
            node_ok(head, children) && children.iter().all(is_normal_form)
        }
    }
}

/// The per-node rules (2, 4, 5 and the `Opaque` part of 6) for one node.
fn node_ok(head: &Head, children: &[Expr]) -> bool {
    match head {
        // Rule 2: n-ary and flat (no child with the same head).
        Head::Add | Head::Mul => {
            children.len() >= 2
                && !children
                    .iter()
                    .any(|c| matches!(c, Expr::Node(h, _) if h == head))
        }
        // Rule 4: binary heads.
        Head::Div
        | Head::Pow
        | Head::Eq
        | Head::Ne
        | Head::Lt
        | Head::Le
        | Head::Gt
        | Head::Ge
        | Head::Define => children.len() == 2,
        // Rule 4: a chained relation has three children.
        Head::Chain(_) => children.len() == 3,
        Head::Declare => declare_ok(children),
        // Rule 4: unary heads.
        Head::Neg | Head::Factorial | Head::Transpose => children.len() == 1,
        // Rule 4: functions take any number of arguments, and their name must be one the
        // parser maps back to the same head, so the printed text reparses to the same node:
        // an `Fn` name is a built-in that parses to `Fn` itself, a `Call` name one the parser
        // does not know as a built-in — and neither an alias or a Greek letter, which
        // normalize to another name (see [`normalizes_to_itself`]).
        Head::Fn(name) => {
            is_builtin_function(name.as_str())
                && !parses_to_own_head(name.as_str())
                && normalizes_to_itself(name.as_str())
        }
        Head::Call(name) => {
            !is_builtin_function(name.as_str()) && normalizes_to_itself(name.as_str())
        }
        // Rule 4: a vector has any number of children — `[]` is the empty list.
        Head::Vector => true,
        Head::Matrix => matrix_ok(children),
        // Rule 5: calculus nodes.
        Head::Diff => children.len() == 3,
        Head::Integral => matches!(children.len(), 2 | 4),
        Head::Limit => limit_ok(children),
        Head::Sum | Head::Product | Head::Taylor => children.len() == 4,
        // Rule 6: opaque engine nodes are never normal.
        Head::Opaque(_) => false,
    }
}

/// Whether the parser maps `name(…)` to a head of its own, or rewrites it to another function,
/// instead of reading it back as `Head::Fn(name)`: a calculus function
/// ([`is_calculus_function`]), `transpose`, or the conditional `if`, which reads as
/// `piecewise`.
fn parses_to_own_head(name: &str) -> bool {
    is_calculus_function(name) || name == TRANSPOSE_FUNCTION || is_if_function(name)
}

/// Whether the parser's name normalization — a Greek letter, a constant alias or a function
/// alias becomes its canonical name — leaves `name` unchanged.
fn normalizes_to_itself(name: &str) -> bool {
    greek_letter_name(name).is_none()
        && canonical_constant(name).is_none()
        && canonical_function(name).is_none()
}

/// Rule 4 for `Matrix`: at least one row, every child a `Vector`, all rows the same length.
fn matrix_ok(children: &[Expr]) -> bool {
    let [first, rest @ ..] = children else {
        return false;
    };
    vector_len(first).is_some_and(|len| rest.iter().all(|c| vector_len(c) == Some(len)))
}

/// The number of items of `expr` if it is a non-empty `Vector`, else `None` (a matrix row
/// Whether a list of `items` is a matrix: every item a non-empty `Vector` of one length (the
/// rows) and no cell a relation or chain.
pub(crate) fn are_matrix_rows<'a>(items: impl IntoIterator<Item = &'a Expr>) -> bool {
    let mut length = None;
    items.into_iter().all(|row| {
        let this = vector_len(row);
        this.is_some()
            && *length.get_or_insert(this) == this
            && !matches!(row, Expr::Node(_, cells) if cells.iter().any(is_relation_or_chain))
    }) && length.is_some()
}

/// candidate): the empty list `[]` is a value, never a matrix row.
pub(crate) fn vector_len(expr: &Expr) -> Option<usize> {
    match expr {
        Expr::Node(Head::Vector, items) if !items.is_empty() => Some(items.len()),
        _ => None,
    }
}

/// Rule 5 for `Limit`: 3 children, or 4 with a one-sided direction (`left` or `right`).
fn limit_ok(children: &[Expr]) -> bool {
    match children.len() {
        3 => true,
        4 => matches!(
            &children[3],
            Expr::Sym(name) if LIMIT_DIRECTIONS.contains(&name.as_str())
        ),
        _ => false,
    }
}

/// Rule 4 for `Declare`: the three-child shape
/// `[Sym(name), Sym(domain), Sym(interval)]`, where the name is not a reserved constant, the
/// domain is one of [`DECLARATION_DOMAINS`], the interval one of [`DECLARATION_INTERVALS`],
/// and `complex` only comes with `all` — or the five-child range shape
/// `[Sym(name), Sym(domain), Sym(range), lower, upper]`, where the domain is not `complex`
/// and the two ends read as a well-formed interval (see [`range_interval`]).
fn declare_ok(children: &[Expr]) -> bool {
    let Some((_, name, domain, interval)) = declare_parts(children) else {
        return false;
    };
    if CONSTANTS.contains(&name.as_str()) || !DECLARATION_DOMAINS.contains(&domain) {
        return false;
    }
    if domain == "complex" {
        // Complex takes no interval.
        return interval == "all";
    }
    if DECLARATION_INTERVALS.contains(&interval) {
        // A stored word, only in the three-child shape.
        return children.len() == 3;
    }
    interval == DECLARATION_RANGE && range_interval(children).is_some()
}
