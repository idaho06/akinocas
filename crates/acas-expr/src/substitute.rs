//! Tree substitution (implementation-plan P4.6; ADR 0018 item 5). Pure tree code: the result is
//! not simplified. Phase 5's Substitute command and definition expansion (P4.7) use it.

use crate::Expr;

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
    let _ = (expr, pairs);
    todo!("P4.6")
}
