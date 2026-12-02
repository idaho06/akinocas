//! Equation arithmetic (input-syntax.md R2–R4, ADR 0018): arithmetic on a relation operand is
//! applied to both sides, giving one relation. A purely syntactic rewrite of the parsed tree; the
//! result is not simplified.

use crate::ast::Expr;
use crate::error::ParseErrorKind;

/// Rewrites every arithmetic node that has a relation operand into one relation, bottom-up
/// (R2, R3), and rejects relations anywhere else (R4). The input and output are in normal form.
///
/// - `+`: the other terms are added to both sides; two relations are added side by side when
///   they are the same kind (`=` with `=`, `<` with `<`, …; never `≠` with `≠`).
/// - `-x` (negation): both sides negated; an inequality flips (`<` ↔ `>`, `≤` ↔ `≥`).
/// - `·` and `/` (relation on the left of `/`): both sides multiplied or divided. For `=` any
///   factor. For an inequality or `≠` the factor must be a non-zero number (a numeric literal,
///   its negation, or products and quotients of those); a negative number flips an inequality.
/// - `expr / relation`: only for `=`. `relation ^ expr`: only for `=`.
/// - A one-argument function of a relation: only for `=`.
/// - Anything else with a relation inside is `RelationOperand`.
pub fn distribute_relations(expr: Expr) -> Result<Expr, ParseErrorKind> {
    let _ = expr;
    todo!("distribute_relations")
}
