//! Approximate.

use acas_engine::{
    Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind, SimplifyOptions,
};
use acas_expr::lexer::LexErrorKind;
use acas_expr::{Decimal, Expr, Head, ParseErrorKind, parse_canonical};

use crate::context::{declared_context, has_free_variable, math, to_ex};

/// What Approximate adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Approximate)]
}

/// Approximates `expr` to `digits` significant digits. A relation is approximated side by
/// side and keeps the head the user typed; any other expression is walked whole (see
/// [`walk`]). The result is the one expression with every maximal numeric subterm that is not
/// an integer replaced by its decimal value.
pub(crate) fn run(expr: &Expr, digits: u32, settings: &EvalSettings) -> EngineResponse {
    let result = super::per_side(expr, |e| walk(e, digits, settings))?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
    })
}

/// Walks `expr` in a single bottom-up pass (see [`walk_node`]): a maximal numeric subterm that
/// is not an integer is replaced by its decimal value (see [`decimal_value`]); an integer stays
/// exact, and anything else keeps its shape with its children walked, so a sum keeps its order
/// and nothing is reordered or re-simplified.
fn walk(expr: &Expr, digits: u32, settings: &EvalSettings) -> Result<Expr, EngineError> {
    match walk_node(expr, digits, settings)? {
        Walked::Integer(expr) | Walked::Rewritten(expr) => Ok(expr),
        Walked::Numeric => decimal_value(expr, digits, settings),
    }
}

/// One subterm of the walk: an integer kept exact, a numeric subterm that is not an integer
/// (evaluated as a whole by the nearest non-numeric ancestor, or by [`walk`] at the root), or a
/// non-numeric subterm rebuilt with its children walked.
enum Walked {
    Integer(Expr),
    Numeric,
    Rewritten(Expr),
}

/// The pass behind [`walk`], a single bottom-up traversal: every node learns from its children
/// whether it is numeric (no child is non-numeric), so no subtree is walked twice. A numeric
/// subterm is evaluated exactly once — as a whole, by its nearest non-numeric ancestor (or by
/// [`walk`] at the root) — the same maximal numeric subterms a top-down walk evaluates.
fn walk_node(expr: &Expr, digits: u32, settings: &EvalSettings) -> Result<Walked, EngineError> {
    if is_integer(expr) {
        return Ok(Walked::Integer(expr.clone()));
    }
    match expr {
        // A binder with no free variable (`int(t, t, 0, 1)`, `sum(1/k, k, 1, 3)`) is a number
        // as a whole: its bound variable is not free, so it is not walked leaf by leaf.
        Expr::Node(head, _) if head.is_binder() && !has_free_variable(expr) => Ok(Walked::Numeric),
        Expr::Node(head, children) => {
            let mut walked = Vec::with_capacity(children.len());
            let mut numeric = true;
            for child in children {
                let child_walked = walk_node(child, digits, settings)?;
                numeric &= !matches!(child_walked, Walked::Rewritten(_));
                walked.push(child_walked);
            }
            if numeric {
                // The whole subterm is numeric: the ancestor (or the root) evaluates the
                // original once, so no rewrite is built here.
                Ok(Walked::Numeric)
            } else {
                let children = children
                    .iter()
                    .zip(walked)
                    .map(|(child, child_walked)| match child_walked {
                        Walked::Integer(expr) | Walked::Rewritten(expr) => Ok(expr),
                        Walked::Numeric => decimal_value(child, digits, settings),
                    })
                    .collect::<Result<Vec<_>, EngineError>>()?;
                Ok(Walked::Rewritten(Expr::Node(head.clone(), children)))
            }
        }
        leaf => {
            if is_numeric(leaf) {
                Ok(Walked::Numeric)
            } else {
                Ok(Walked::Rewritten(leaf.clone()))
            }
        }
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
/// than the constants (`pi`, `e`, `i`, `inf`, `zoo`, `nan`) (a symbol or a function of a free
/// variable is not numeric and stays) — see [`has_free_variable`].
fn is_numeric(expr: &Expr) -> bool {
    !has_free_variable(expr)
}

/// The decimal value of one numeric subterm in a fresh symplex context with the subterm's
/// free variables declared (see [`declared_context`]): the subterm alone is converted with
/// trig arguments in radians (see [`to_ex`]), then evaluated to `digits` significant
/// digits, correctly rounded by symplex, with no padding (`1/8` → `0.125`). An infinite or
/// undefined value (`1/0`, `0/0`, `inf`) has no finite decimal form, so `eval_decimal` fails
/// on it: the subterm is then simplified exactly (see [`exact_value`]) and kept as that value
/// (`zoo`, `nan`, `inf`, `-inf`); any other evaluation failure is a math error. A result whose
/// power of ten is past the decimal cap
/// ([`Decimal::MAX_EXP10`] — symplex prints it as e.g. `1e-200000`, which the lexer refuses
/// with [`LexErrorKind::NumberTooLarge`]) is too large, not an internal error; any other
/// parse failure is.
fn decimal_value(expr: &Expr, digits: u32, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = declared_context(expr, settings)?;
    let ex = to_ex(&ctx, expr, settings)?;
    let text = match ex.eval_decimal(digits) {
        Ok(text) => text,
        Err(e) => return exact_value(expr, settings).ok_or_else(|| math(e)),
    };
    parse_canonical(&text).map_err(|e| match e.kind {
        ParseErrorKind::Lex(LexErrorKind::NumberTooLarge) => EngineError::TooLarge(format!(
            "the result needs a power of ten beyond ±{}",
            Decimal::MAX_EXP10
        )),
        _ => EngineError::Internal(format!("symplex's decimal {text:?} does not parse: {e:?}")),
    })
}

/// The exact value of a numeric subterm that has no finite decimal form, when that value is
/// infinite or undefined: the subterm simplified exactly with the default options (the same
/// pipeline Simplify runs, see [`super::simplify`]), kept as it is when it is `zoo`, `nan`,
/// `inf` or `-inf`. `None` for any other result or any failure, so the caller reports the
/// original evaluation error.
fn exact_value(expr: &Expr, settings: &EvalSettings) -> Option<Expr> {
    let output = super::simplify::run(expr, &SimplifyOptions::default(), settings).ok()?;
    let mut results = output.results.into_iter();
    let only = match (results.next(), results.next()) {
        (Some(only), None) => only,
        _ => return None,
    };
    match &only {
        Expr::Sym(name) if matches!(name.as_str(), "zoo" | "nan" | "inf") => Some(only),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [Expr::Sym(name)] if name.as_str() == "inf" => Some(only),
            _ => None,
        },
        _ => None,
    }
}
