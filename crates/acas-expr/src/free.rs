//! Free variables that respect binders.

use std::collections::BTreeSet;

use crate::ast::{BinderRole, Head};
use crate::names::CONSTANTS;
use crate::{Expr, Name};

/// The distinct free variables of `expr`, in name order: every `Sym` except the constants
/// (`pi`, `e`, `i`, `inf`, `zoo`, `nan`, `deg`, `rad`), the bound variable inside its binder's body, a
/// limit's direction, and a declaration's domain and interval (only its declared name is a
/// variable).
pub fn free_variables(expr: &Expr) -> BTreeSet<Name> {
    free_variable_names(expr).into_iter().cloned().collect()
}

/// [`free_variables`], borrowed from `expr`: one walk, no copies.
pub fn free_variable_names(expr: &Expr) -> BTreeSet<&Name> {
    let mut free = BTreeSet::new();
    walk(expr, &mut Vec::new(), &mut |name| {
        free.insert(name);
        false
    });
    free
}

/// Whether `expr` has a free variable — the same notion of free as [`free_variable_names`]
/// (the constants, the bound variable inside its binder's body, and a limit's direction
/// excluded) — but returns `true` at the first free symbol instead of building the set.
pub fn has_free_variable(expr: &Expr) -> bool {
    walk(expr, &mut Vec::new(), &mut |_| true)
}

/// Walks `expr` visiting each free variable, with the same binder logic as
/// [`free_variable_names`]; `bound` holds the variables bound by the binders around `expr`.
/// `visit` returns whether to stop the walk early; the return value says whether it did.
fn walk<'a, V>(expr: &'a Expr, bound: &mut Vec<&'a Name>, visit: &mut V) -> bool
where
    V: FnMut(&'a Name) -> bool,
{
    match expr {
        Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) && !bound.contains(&name) => {
            visit(name)
        }
        Expr::Node(head, children) => {
            // A declaration's child 0 is the declared variable; its domain and interval
            // (children 1 and 2) are words, never free variables.
            if *head == Head::Declare {
                return children
                    .first()
                    .is_some_and(|child| walk(child, bound, visit));
            }
            for (i, child) in children.iter().enumerate() {
                let stop = match expr.binder_role(i) {
                    Some(BinderRole::BoundVariable | BinderRole::Direction) => false,
                    Some(BinderRole::Body) => {
                        // Every variable this binder binds — one, or the unknowns of a
                        // `solve` vector — is bound in the body.
                        let vars = expr.bound_variables();
                        let depth = bound.len();
                        bound.extend(vars.iter().copied());
                        let stop = walk(child, bound, visit);
                        bound.truncate(depth);
                        stop
                    }
                    Some(BinderRole::Outside) | None => walk(child, bound, visit),
                };
                if stop {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}
