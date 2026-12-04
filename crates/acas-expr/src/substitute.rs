//! Tree substitution (implementation-plan P4.6; ADR 0018 item 5). Pure tree code: the result is
//! not simplified. Phase 5's Substitute command and definition expansion (P4.7) use it.

use crate::ast::{Expr, Head, Name};

/// Replaces every subtree of `expr` equal to a pattern with that pattern's value, all pairs at
/// once.
///
/// - **Simultaneous:** `x → y, y → x` swaps; an inserted value is never searched again, so
///   `x → x + 1` ends.
/// - **Top-down, first pair wins:** a subtree that equals a pattern is replaced whole, before its
///   children are looked at; when several patterns equal it, the first pair is used.
/// - **Structural:** a pattern matches subtrees equal to it (`==`). A symbol pattern matches only
///   `Sym` leaves, never a function's name.
/// - **Bound variables** (P): in `Diff [f, x, n]`, `Integral [f, x, (a, b)]`, `Limit [f, x, p,
///   (dir)]`, `Sum`/`Product [f, k, a, b]` and `Taylor [f, x, p, n]`, child 1 is the bound
///   variable. It is never replaced, and inside the body (child 0) no pattern containing that
///   variable matches. The other children (bounds, point, order) are outside the binding and
///   are substituted. A limit's direction (`left`/`right`) is never replaced.
/// - **Nesting kept:** an inserted value keeps its own node, so a sum inserted into a sum stays
///   nested (ADR 0021 §2). The result need not be in normal form.
pub fn substitute(expr: &Expr, pairs: &[(Expr, Expr)]) -> Expr {
    let refs: Vec<&(Expr, Expr)> = pairs.iter().collect();
    subst(expr, &refs)
}

/// Substitutes `expr` against `pairs` (as references, so a binder can pass on a filtered list).
///
/// Top-down: a subtree equal to a pattern is replaced whole by the first matching pair's value
/// and is not descended into; otherwise leaves are cloned and a node is rebuilt child by child.
fn subst(expr: &Expr, pairs: &[&(Expr, Expr)]) -> Expr {
    if let Some(pair) = pairs.iter().find(|p| p.0 == *expr) {
        return pair.1.clone();
    }
    let Expr::Node(head, children) = expr else {
        return expr.clone();
    };
    // A binding head with a `Sym` in child 1 binds that variable in its body (child 0).
    let bound_var = match (is_binder(head), children.get(1)) {
        (true, Some(Expr::Sym(name))) => Some(name),
        _ => None,
    };
    let children: Vec<Expr> = children
        .iter()
        .enumerate()
        .map(|(i, child)| match (bound_var, i) {
            // The body: only patterns without the bound variable may match.
            (Some(var), 0) => subst(child, &without_symbol(pairs, var)),
            // The bound variable itself, and a limit's direction, are kept as is.
            (Some(_), 1) => child.clone(),
            (Some(_), 3) if matches!(head, Head::Limit) => child.clone(),
            // Bounds, point and order are outside the binding.
            _ => subst(child, pairs),
        })
        .collect();
    Expr::Node(head.clone(), children)
}

/// The pairs whose pattern does not mention `var`: only those may match inside a body that
/// binds `var`.
fn without_symbol<'a>(pairs: &[&'a (Expr, Expr)], var: &Name) -> Vec<&'a (Expr, Expr)> {
    pairs
        .iter()
        .copied()
        .filter(|(pattern, _)| !contains_symbol(pattern, var))
        .collect()
}

/// Whether `expr` has a `Sym` leaf named `name` anywhere in the tree.
fn contains_symbol(expr: &Expr, name: &Name) -> bool {
    match expr {
        Expr::Sym(n) => n == name,
        Expr::Node(_, children) => children.iter().any(|c| contains_symbol(c, name)),
        _ => false,
    }
}

/// Whether `head` binds its child 1 as a variable: `Diff`, `Integral`, `Limit`, `Sum`, `Product`,
/// `Taylor`.
fn is_binder(head: &Head) -> bool {
    matches!(
        head,
        Head::Diff | Head::Integral | Head::Limit | Head::Sum | Head::Product | Head::Taylor
    )
}
