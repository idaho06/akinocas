//! Free variables that respect binders (implementation-plan P5.0a).

use std::collections::BTreeSet;

use crate::ast::BinderRole;
use crate::names::CONSTANTS;
use crate::{Expr, Name};

/// The distinct free variables of `expr`, in name order: every `Sym` except the constants
/// (`pi`, `e`, `i`, `inf`), the bound variable inside its binder's body, and a limit's
/// direction. Bounds, points and orders are outside the binding.
pub fn free_variables(expr: &Expr) -> BTreeSet<Name> {
    free_variable_names(expr).into_iter().cloned().collect()
}

/// [`free_variables`], borrowed from `expr`: one walk, no copies.
pub fn free_variable_names(expr: &Expr) -> BTreeSet<&Name> {
    let mut free = BTreeSet::new();
    collect(expr, &mut Vec::new(), &mut free);
    free
}

/// Adds the free variables of `expr` to `free`; `bound` holds the variables bound by the
/// binders around `expr`.
fn collect<'a>(expr: &'a Expr, bound: &mut Vec<&'a Name>, free: &mut BTreeSet<&'a Name>) {
    match expr {
        Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) && !bound.contains(&name) => {
            free.insert(name);
        }
        Expr::Node(_, children) => {
            for (i, child) in children.iter().enumerate() {
                match expr.binder_role(i) {
                    Some(BinderRole::BoundVariable | BinderRole::Direction) => {}
                    Some(BinderRole::Body) => match expr.bound_variable() {
                        Some(var) => {
                            bound.push(var);
                            collect(child, bound, free);
                            bound.pop();
                        }
                        None => collect(child, bound, free),
                    },
                    Some(BinderRole::Outside) | None => collect(child, bound, free),
                }
            }
        }
        _ => {}
    }
}
