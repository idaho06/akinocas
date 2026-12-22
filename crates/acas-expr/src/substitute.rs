//! Tree substitution. Pure tree code: the result is not simplified.

use crate::ast::{BinderRole, Expr, Head, Name, build};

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
///   (dir)]`, `Sum`/`Product [f, k, a, b]`, `Taylor [f, x, p, n]` and the list generators
///   `vector(f, k, …)`, `iterates(f, x, …)`, `iterate(f, x, …)` and `solve(eq, x)` — whose
///   unknowns may also be a vector, `solve(eqs, [x, y])`, binding them all — child 1 is the
///   bound variable. It is never replaced, and inside the body (child 0) no pattern
///   containing any bound variable matches. The other children (bounds, point, order) are
///   outside the binding and are substituted. A limit's direction (`left`/`right`) is never
///   replaced.
/// - **Declarations**: in `Declare [name, domain, interval, …]` only the name (child 0)
///   is substituted; the domain, the interval word and the range's bound ends are words,
///   never replaced.
/// - **Nesting kept:** an inserted value keeps its own node, so a sum inserted into a sum stays
///   nested. The result need not be in normal form.
pub fn substitute(expr: &Expr, pairs: &[(Expr, Expr)]) -> Expr {
    let refs: Vec<&(Expr, Expr)> = pairs.iter().collect();
    subst(expr, &refs, Mode::Scoped)
}

/// Replaces every subtree of `expr` equal to a pattern with that pattern's value, all pairs at
/// once, with the same rules as [`substitute`]: simultaneous (an inserted value is never
/// searched again), top-down with the first pair winning, structural (a symbol pattern matches only
/// `Sym` leaves), and a declaration's domain, interval word and range ends (children 1 on) as well as a
/// limit's direction are words, never replaced — except that a binder protects nothing: the
/// bound variable (child 1) and the body (child 0) are substituted like any other child.
///
/// This is the replacement a function call performs: the argument is pasted into the body as
/// text. With `g(x) := diff(x^3, x, 1)`, the call `g(2)` becomes
/// `diff(2^3, 2, 1)` and `g(y)` becomes `diff(y^3, y, 1)`.
pub fn substitute_text(expr: &Expr, pairs: &[(Expr, Expr)]) -> Expr {
    let refs: Vec<&(Expr, Expr)> = pairs.iter().collect();
    subst(expr, &refs, Mode::Textual)
}

/// How `subst` treats the children of a binder.
#[derive(Clone, Copy)]
enum Mode {
    /// A binder protects its bound variable: the variable is kept and only patterns without it
    /// match in the body (the [`substitute`] behaviour).
    Scoped,
    /// A binder protects nothing: the bound variable and the body are substituted like any other
    /// child (the [`substitute_text`] behaviour).
    Textual,
}

/// Substitutes `expr` against `pairs` (as references, so a binder can pass on a filtered list),
/// in `mode`.
///
/// Top-down: a subtree equal to a pattern is replaced whole by the first matching pair's value
/// and is not descended into; otherwise leaves are cloned and a node is rebuilt child by child.
fn subst(expr: &Expr, pairs: &[&(Expr, Expr)], mode: Mode) -> Expr {
    if let Some(pair) = pairs.iter().find(|p| p.0 == *expr) {
        return pair.1.clone();
    }
    let Expr::Node(head, children) = expr else {
        return expr.clone();
    };
    // A binding head with a `Sym` in child 1 binds that variable in its body (child 0), and a
    // `solve` unknowns vector binds them all; only in scoped mode are they protected.
    let bound_vars = match mode {
        Mode::Scoped => expr.bound_variables(),
        Mode::Textual => Vec::new(),
    };
    let children: Vec<Expr> = children
        .iter()
        .enumerate()
        .map(|(i, child)| {
            // A declaration's domain, interval word and range ends (children 1 on) are
            // words, never substituted; only the declared name (child 0) is.
            if *head == Head::Declare && i > 0 {
                return child.clone();
            }
            match expr.binder_role(i) {
                // The body: in scoped mode only patterns mentioning none of the bound
                // variables may match.
                Some(BinderRole::Body) if !bound_vars.is_empty() => {
                    subst(child, &without_symbols(pairs, &bound_vars), mode)
                }
                // The bound-variable child is kept as is in scoped mode, even when it is not a
                // plain `Sym` and binds nothing — it is never replaced; a limit's direction, a
                // word, is kept in both modes.
                Some(BinderRole::BoundVariable) if matches!(mode, Mode::Scoped) => child.clone(),
                Some(BinderRole::Direction) => child.clone(),
                // Bounds, point and order are outside the binding; in textual mode the body
                // and the bound variable are substituted like any other child.
                _ => subst(child, pairs, mode),
            }
        })
        .collect();
    match head {
        // Substituting into a list, or a list into it, can make or unmake a matrix.
        Head::Vector | Head::Matrix => build::list(children),
        _ => Expr::Node(head.clone(), children),
    }
}

/// The pairs whose pattern mentions none of `names`: only those may match inside a body that
/// binds `names`.
fn without_symbols<'a>(pairs: &[&'a (Expr, Expr)], names: &[&Name]) -> Vec<&'a (Expr, Expr)> {
    pairs
        .iter()
        .copied()
        .filter(|(pattern, _)| !names.iter().any(|name| contains_symbol(pattern, name)))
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
