//! Free variables that respect binders (implementation-plan P5.0a).

use std::collections::BTreeSet;

use crate::{Expr, Name};

/// The distinct free variables of `expr`, in name order: every `Sym` except the constants
/// (`pi`, `e`, `i`, `inf`), the bound variable inside its binder's body, and a limit's
/// direction. Bounds, points and orders are outside the binding.
pub fn free_variables(expr: &Expr) -> BTreeSet<Name> {
    let _ = expr;
    todo!("P5.0a")
}
