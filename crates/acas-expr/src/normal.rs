//! The normal-form check (architecture.md §4.1, input-syntax.md C3).

use crate::ast::{Expr, Head};
use crate::names::{CONSTANTS, DECLARATION_DOMAINS, DECLARATION_INTERVALS, LIMIT_DIRECTIONS};
use num_bigint::Sign;

/// Whether `expr` is in normal form: the six rules listed in the [`crate::ast`] module docs,
/// checked at every node of the tree.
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
        Head::Declare => declare_ok(children),
        // Rule 4: unary heads.
        Head::Neg | Head::Factorial | Head::Transpose => children.len() == 1,
        // Rule 4: functions take any number of arguments.
        Head::Fn(_) | Head::Call(_) => true,
        Head::Vector => !children.is_empty(),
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

/// Rule 4 for `Matrix`: at least one row, every child a `Vector`, all rows the same length.
fn matrix_ok(children: &[Expr]) -> bool {
    let [first, rest @ ..] = children else {
        return false;
    };
    vector_len(first).is_some_and(|len| rest.iter().all(|c| vector_len(c) == Some(len)))
}

/// The number of items of `expr` if it is a `Vector`, else `None` (a matrix row candidate, S1).
pub(crate) fn vector_len(expr: &Expr) -> Option<usize> {
    match expr {
        Expr::Node(Head::Vector, items) => Some(items.len()),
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

/// Rule 4 for `Declare` (implementation-plan P9.8b; derive-reference checks 44–48): exactly
/// `[Sym(name), Sym(domain), Sym(interval)]`, where the name is not a reserved constant, the
/// domain is one of [`DECLARATION_DOMAINS`], the interval one of [`DECLARATION_INTERVALS`],
/// and `complex` only comes with `all`.
fn declare_ok(children: &[Expr]) -> bool {
    let [name, domain, interval] = children else {
        return false;
    };
    let (Expr::Sym(name), Expr::Sym(domain), Expr::Sym(interval)) = (name, domain, interval) else {
        return false;
    };
    !CONSTANTS.contains(&name.as_str())
        && DECLARATION_DOMAINS.contains(&domain.as_str())
        && DECLARATION_INTERVALS.contains(&interval.as_str())
        && (domain.as_str() != "complex" || interval.as_str() == "all")
}
