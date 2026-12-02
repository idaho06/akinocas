//! Canonical text, the storage format (input-syntax.md C1–C6).
//!
//! [`print_canonical`] writes a tree in word mode with explicit `*`, the C5 layout and only the
//! parentheses the tree needs; [`parse_canonical`] reads it back in the fixed canonical context
//! (C2): word mode, no implicit multiplication, every `name(` a function application. For every
//! tree the parser produces, `parse_canonical(&print_canonical(e)) == Ok(e)` (C3).

use crate::ast::Expr;
use crate::error::ParseError;

/// Prints `expr` as canonical text (C1, C5, C6).
pub fn print_canonical(expr: &Expr) -> String {
    let _ = expr;
    todo!("print_canonical")
}

/// Parses canonical text in the fixed canonical context (C2): word mode, no implicit
/// multiplication (juxtaposition is `UnexpectedToken`), and every `name(` is an application —
/// a built-in function, a calculus function, or else a user function call of any arity. No
/// user names or entries are known.
pub fn parse_canonical(text: &str) -> Result<Expr, ParseError> {
    let _ = text;
    todo!("parse_canonical")
}
