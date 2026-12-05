//! Approximate (implementation-plan P4.14; ADR 0021 §7; derive-reference §2a, §2b check 2).

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Head, parse_canonical};

use crate::context::{declare, new_context, to_radians};
use crate::to_tree;

/// What Approximate adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Approximate)]
}

/// Approximates `expr` to `digits` significant digits. A relation is approximated side by
/// side and keeps the head the user typed (S6 §1); any other expression is walked whole (see
/// [`walk`]). The result is the one expression with every maximal numeric subterm that is not
/// an integer replaced by its decimal value.
pub(crate) fn run(expr: &Expr, digits: u32, settings: &EvalSettings) -> EngineResponse {
    let result = super::per_side(expr, |e| walk(e, digits, settings))?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
    })
}

/// Walks `expr` top-down: a maximal numeric subterm that is not an integer is replaced by its
/// decimal value (see [`decimal_value`]); an integer stays exact, and anything else keeps its
/// shape with its children walked, so a sum keeps its order and nothing is reordered or
/// re-simplified.
fn walk(expr: &Expr, digits: u32, settings: &EvalSettings) -> Result<Expr, EngineError> {
    if is_integer(expr) {
        return Ok(expr.clone());
    }
    if is_numeric(expr) {
        return decimal_value(expr, digits, settings);
    }
    match expr {
        Expr::Node(head, children) => Ok(Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| walk(child, digits, settings))
                .collect::<Result<Vec<_>, EngineError>>()?,
        )),
        leaf => Ok(leaf.clone()),
    }
}

/// Whether `expr` is an integer: an `Int`, or the negation of one. Integers stay exact
/// (`2` → `2`, `123456789` → `123456789`).
fn is_integer(expr: &Expr) -> bool {
    match expr {
        Expr::Int(_) => true,
        Expr::Node(Head::Neg, children) => matches!(children.as_slice(), [Expr::Int(_)]),
        _ => false,
    }
}

/// Whether `expr` holds no free variable, so symplex can evaluate it: no `Sym` leaf other
/// than the constants `pi`, `e`, `i`, `inf` (a symbol or a function of a free variable is
/// not numeric and stays).
fn is_numeric(expr: &Expr) -> bool {
    !has_free_symbol(expr)
}

/// Whether `expr` has a `Sym` leaf whose name is not one of the constants.
fn has_free_symbol(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(name) => !CONSTANTS.contains(&name.as_str()),
        Expr::Node(_, children) => children.iter().any(has_free_symbol),
        _ => false,
    }
}

/// The decimal value of one numeric subterm in a fresh symplex context (see [`new_context`]):
/// the subterm alone is declared, its trig arguments are converted from degrees (P4.8),
/// converted with [`to_tree`], and evaluated to `digits` significant digits, correctly
/// rounded by symplex, with no padding (`1/8` → `0.125`). A symplex error is a math error.
fn decimal_value(expr: &Expr, digits: u32, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = new_context(settings);
    declare(&ctx, expr, settings)?;
    let tree = to_tree(&to_radians(expr, settings))?;
    let text = ctx
        .from_tree(&tree)
        .eval_decimal(digits)
        .map_err(|e| EngineError::Math(e.to_string()))?;
    parse_canonical(&text).map_err(|e| {
        EngineError::Internal(format!("symplex's decimal {text:?} does not parse: {e:?}"))
    })
}
