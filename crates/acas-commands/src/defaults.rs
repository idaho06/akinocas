//! Argument defaults taken from the target expression (derive-reference §2c).

use acas_expr::{Expr, Name, free_variables};

/// The default variable of a command on `expr` (derive-reference §2c check 14): `x` if it is
/// free in `expr`, else `y`, else `z`, else the first free variable alphabetically; `None`
/// when `expr` has no free variable. Bound variables do not count
/// ([`acas_expr::free_variables`]).
pub fn preferred_variable(expr: &Expr) -> Option<Name> {
    let free = free_variables(expr);
    for name in ["x", "y", "z"] {
        if let Some(found) = free.iter().find(|n| n.as_str() == name) {
            return Some(found.clone());
        }
    }
    free.into_iter().next()
}
