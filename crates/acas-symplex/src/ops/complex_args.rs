//! The split of a function of a complex constant into its rectangular form `re + im*i`:
//! Simplify writes `sin(3+4*i)`, `ln(-2)`, `sqrt(i)` and the like as a real part plus an
//! imaginary part times `i`, keeping the hyperbolic parts as `cosh`/`sinh`. The pass runs
//! after the main pipeline has simplified in symplex and converted back, so an identity
//! symplex knows (`sin(z)^2 + cos(z)^2` → `1`) is found first. A target node is rewritten
//! only when the parts of its value are determined — a variable that is not real leaves
//! the call as typed — and only when the rewrite keeps the value. Invariants: every node is
//! rewritten at most once per Simplify (the rewritten nodes have real arguments, so the
//! pass cannot trigger itself), and when the pass rewrote anything the result goes through
//! the complex-quotient pass and is simplified once more, so no `i` is left in a
//! denominator.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::{Expr, Head};
use num_bigint::Sign;
use symplex::context::Context;
use symplex::prelude::Ex;

use super::complex::{has_part_call, real_imag_parts, rectangular_sum, to_ex_unscaled};
use super::rational;
use crate::context::{free_names, from_ex};
use crate::ops::simplify::numeric_value;
use crate::present::contains_sym;
use crate::to_tree;

/// Splits every function of a complex constant in `expr` into `re + im*i` (see the module
/// docs), walking bottom-up. Returns the rewritten expression together with its simplified
/// symplex value when it rewrote anything — the result is then put through the
/// complex-quotient pass (see [`super::complex::rectangular`]) and simplified once more in
/// `ctx` — and `None` when nothing was rewritten, so the caller keeps its own expression
/// and value. The expression is already in radians, so the conversion back uses
/// [`to_ex_unscaled`].
pub(crate) fn pass(
    expr: &Expr,
    ctx: &Context,
    settings: &EvalSettings,
) -> Result<Option<(Expr, Ex)>, EngineError> {
    let (rewritten, changed) = walk(expr, ctx)?;
    if !changed || to_tree(&rewritten).is_err() {
        // Nothing rewritten, or a subtree no symplex tree can hold: the pass stands down.
        return Ok(None);
    }
    let rectangular = super::complex::rectangular(&rewritten, settings)?;
    let ex = rational::pass(ctx, &to_ex_unscaled(ctx, &rectangular)?.simplify());
    Ok(Some((from_ex(&ex)?, ex)))
}

/// Walks `expr` bottom-up (children first), rewriting every target node (see [`rewrite`]);
/// returns the walked expression and whether anything was rewritten.
fn walk(expr: &Expr, ctx: &Context) -> Result<(Expr, bool), EngineError> {
    match expr {
        Expr::Node(head, children) => {
            let mut changed = false;
            let children = children
                .iter()
                .map(|child| {
                    let (child, child_changed) = walk(child, ctx)?;
                    changed |= child_changed;
                    Ok(child)
                })
                .collect::<Result<Vec<_>, EngineError>>()?;
            let node = Expr::Node(head.clone(), children);
            match rewrite(&node, ctx)? {
                Some(rewritten) => Ok((rewritten, true)),
                None => Ok((node, changed)),
            }
        }
        leaf => Ok((leaf.clone(), false)),
    }
}

/// Rewrites one walked node when it is a target, else returns `None`: a one-argument
/// `sin`/`cos`/`tan`/`sinh`/`cosh`/`tanh`/`exp`/`ln`/`sqrt` call, or a `Pow` (an `e^w` power
/// reads as `exp(w)`).
fn rewrite(node: &Expr, ctx: &Context) -> Result<Option<Expr>, EngineError> {
    if !is_target(node) || to_tree(node).is_err() {
        // Not a target, or a subtree no symplex tree can hold: the node stays as typed.
        return Ok(None);
    }
    match node {
        Expr::Node(Head::Fn(name), children) => match children.as_slice() {
            [arg] => match name.as_str() {
                "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh" => {
                    split_call(node, arg, ctx, false)
                }
                "exp" => split_call(node, arg, ctx, true),
                "ln" => ln(node, arg, ctx),
                "sqrt" => power(node, arg, None, ctx),
                _ => Ok(None),
            },
            _ => Ok(None),
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] if is_euler(base) => split_call(node, exp, ctx, true),
            [base, exp] => power(node, base, Some(exp), ctx),
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

/// Whether `node` has a target's shape (see [`rewrite`]).
fn is_target(node: &Expr) -> bool {
    match node {
        Expr::Node(Head::Fn(name), children) => {
            children.len() == 1
                && matches!(
                    name.as_str(),
                    "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh" | "exp" | "ln" | "sqrt"
                )
        }
        Expr::Node(Head::Pow, _) => true,
        _ => false,
    }
}

/// Rewrites the one-argument call `node` on its argument `arg` as `re + im*i` when the
/// argument holds `i`, is not provably real and the parts of the value are determined. With
/// `refuse_trig_parts` (the `exp` rule) a part that holds a `sin`/`cos` call refuses the
/// rewrite, so `exp(1+i)` and `e^i` stay as typed.
fn split_call(
    node: &Expr,
    arg: &Expr,
    ctx: &Context,
    refuse_trig_parts: bool,
) -> Result<Option<Expr>, EngineError> {
    if !contains_sym(arg, "i") || to_ex_unscaled(ctx, arg)?.is_real_valued() == Some(true) {
        return Ok(None);
    }
    let Some(parts) = real_imag_parts(&to_ex_unscaled(ctx, node)?)? else {
        return Ok(None);
    };
    if refuse_trig_parts && (has_trig_call(&parts.re_expr) || has_trig_call(&parts.im_expr)) {
        return Ok(None);
    }
    Ok(Some(rectangular_sum(&parts)))
}

/// Rewrites `ln(z)` as `re + im*i` when `z` is a constant (no free variable) that is
/// non-real or a negative number — `ln(1+i)`, `ln(-2)` — and whose parts hold no opaque
/// argument call, which refuses the rewrite.
fn ln(node: &Expr, arg: &Expr, ctx: &Context) -> Result<Option<Expr>, EngineError> {
    if !free_names(arg).is_empty() {
        return Ok(None);
    }
    let negative = numeric_value(arg).is_some_and(|v| v.numer().sign() == Sign::Minus);
    if !contains_sym(arg, "i") && !negative {
        return Ok(None);
    }
    let Some(parts) = real_imag_parts(&to_ex_unscaled(ctx, node)?)? else {
        return Ok(None);
    };
    if has_opaque_phase(&parts.re_expr) || has_opaque_phase(&parts.im_expr) {
        return Ok(None);
    }
    Ok(Some(rectangular_sum(&parts)))
}

/// Rewrites the power `node` = `base^exp` — `exp = None` is the `sqrt` form, read as `1/2` —
/// when it is a power of constants whose base holds `i` and whose exponent is not an
/// integer: a real exponent splits the value directly (`sqrt(i)` → `sqrt(2)/2 +
/// sqrt(2)/2*i`), an exponent that holds `i` goes through `z^w = exp(w*ln(z))` (`i^i` →
/// `e^(-pi/2)`). A real base with a complex exponent (`2^(1+i)`) is not a target.
fn power(
    node: &Expr,
    base: &Expr,
    exp: Option<&Expr>,
    ctx: &Context,
) -> Result<Option<Expr>, EngineError> {
    if !free_names(node).is_empty() || !contains_sym(base, "i") {
        return Ok(None);
    }
    let Some(exp) = exp else {
        return split_node(node, ctx);
    };
    if numeric_value(exp).is_some_and(|v| v.is_integer()) {
        return Ok(None); // an integer power is evaluated elsewhere
    }
    if !contains_sym(exp, "i") {
        return split_node(node, ctx);
    }
    let z = to_ex_unscaled(ctx, base)?;
    let w = to_ex_unscaled(ctx, exp)?;
    split_ex(&(&w * &z.ln()).exp().simplify())
}

/// The symplex value `ex` as `re + im*i` when its parts are determined (see
/// [`real_imag_parts`]).
fn split_ex(ex: &Ex) -> Result<Option<Expr>, EngineError> {
    Ok(real_imag_parts(ex)?.map(|parts| rectangular_sum(&parts)))
}

/// The node `node`, converted in `ctx` without the trig degree scaling, split (see
/// [`split_ex`]).
fn split_node(node: &Expr, ctx: &Context) -> Result<Option<Expr>, EngineError> {
    split_ex(&to_ex_unscaled(ctx, node)?)
}

/// Whether `base` is Euler's number `e`, so the power `e^w` reads as `exp(w)`.
fn is_euler(base: &Expr) -> bool {
    matches!(base, Expr::Sym(name) if name.as_str() == "e")
}

/// Whether `expr` holds a `sin` or `cos` call anywhere below.
fn has_trig_call(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) => matches!(name.as_str(), "sin" | "cos"),
        Expr::Node(_, children) => children.iter().any(has_trig_call),
        _ => false,
    }
}

/// Whether `expr` holds a call the split cannot spell exactly: a complex-part call (see
/// [`has_part_call`]) or an opaque argument (`arg`, `Atan2`/`atan2`).
fn has_opaque_phase(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) => {
            has_part_call(expr) || matches!(name.as_str(), "arg" | "Atan2" | "atan2")
        }
        Expr::Node(Head::Opaque(name), _) => name == "arg",
        Expr::Node(_, children) => children.iter().any(has_opaque_phase),
        _ => false,
    }
}
