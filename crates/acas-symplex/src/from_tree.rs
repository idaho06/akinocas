//! `symplex::tree::ExprTree` → our AST (implementation-plan P2.4; S1 §2, L111).
//!
//! The conversion is structural: it never simplifies or rewrites for presentation (that is the
//! presentation pass, P2.5). Engine functions we have no head for keep every argument; variants we
//! cannot classify become `Opaque` nodes.

use crate::ConvertError;
use acas_expr::Expr;
use symplex::tree::ExprTree;

/// Converts a symplex tree to an expression.
///
/// Fails only on malformed numbers (a numerator or denominator that is not an integer, or a zero
/// denominator).
pub fn from_tree(tree: &ExprTree) -> Result<Expr, ConvertError> {
    let _ = tree;
    todo!()
}
