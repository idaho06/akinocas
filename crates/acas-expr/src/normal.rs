//! The normal-form check (architecture.md §4.1, input-syntax.md C3).

use crate::ast::Expr;

/// Whether `expr` is in normal form: the six rules listed in the [`crate::ast`] module docs,
/// checked at every node of the tree.
pub fn is_normal_form(expr: &Expr) -> bool {
    let _ = expr;
    todo!("is_normal_form")
}
