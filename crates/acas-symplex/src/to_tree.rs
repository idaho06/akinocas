//! Our AST → `symplex::tree::ExprTree` (implementation-plan P2.3; S1 §1–§3).

use acas_expr::Expr;
use symplex::tree::ExprTree;

/// Why an expression could not be converted.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    /// The expression is valid but symplex's tree cannot hold it (definitions, vectors and
    /// matrices, one-sided limits, opaque nodes, symbolic derivative orders).
    #[error("unsupported by the engine: {0}")]
    Unsupported(String),
    /// The tree breaks the AST's normal form (for example a wrong number of children).
    #[error("malformed expression: {0}")]
    Malformed(String),
}

/// Converts an expression to a symplex tree.
pub fn to_tree(expr: &Expr) -> Result<ExprTree, ConvertError> {
    let _ = expr;
    todo!()
}
