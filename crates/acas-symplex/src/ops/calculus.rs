//! The calculus pass of Simplify's walk: `Diff` and `Integral` nodes (implementation-plan
//! P4.17a; derive-reference §7). Every other node passes through unchanged; `Limit`, `Sum`,
//! `Product` and `Taylor` are later steps.

use acas_engine::{Capability, EngineError, EvalSettings};
use acas_expr::{Expr, Head};
use symplex::context::Context;
use symplex::expr::Ex;

use crate::context::{declare, new_context, to_radians};
use crate::{from_tree, to_tree};

/// Evaluates the `Diff` and `Integral` nodes of `expr` in a fresh symplex context (the children
/// are already evaluated: Simplify's walk is bottom-up). A node symplex cannot evaluate — an
/// integral with no closed form, a divergent definite integral — stays as it was.
pub(crate) fn eval(expr: Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    match &expr {
        Expr::Node(Head::Diff, children) => eval_diff(&expr, children, settings),
        Expr::Node(Head::Integral, children) => eval_integral(&expr, children, settings),
        _ => Ok(expr),
    }
}

/// What this pass adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}

/// `Diff [f, x, n]`: the `n`th derivative of `f` with respect to `x` (`n = 0` is `f` itself). A
/// variable that is not a symbol, or an order that is not a non-negative integer, stays
/// unchanged.
fn eval_diff(node: &Expr, children: &[Expr], settings: &EvalSettings) -> Result<Expr, EngineError> {
    let [body, var, order] = children else {
        return Ok(node.clone());
    };
    let (Expr::Sym(name), Expr::Int(n)) = (var, order) else {
        return Ok(node.clone());
    };
    let Some(n) = usize::try_from(n).ok() else {
        return Ok(node.clone());
    };
    if n == 0 {
        return Ok(body.clone());
    }
    let ctx = new_context(settings);
    declare(&ctx, node, settings)?;
    let body = to_ex(&ctx, body, settings)?;
    let result = body.diff_n(&ctx.symbol(name.as_str()), n);
    finish(node, &result)
}

/// `Integral [f, x]` or `[f, x, a, b]`: the indefinite, respectively definite, integral of `f`
/// with respect to `x` (the bounds may be infinite). A variable that is not a symbol stays
/// unchanged.
fn eval_integral(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let (body, var, bounds) = match children {
        [body, var] => (body, var, None),
        [body, var, lo, hi] => (body, var, Some((lo, hi))),
        _ => return Ok(node.clone()),
    };
    let Expr::Sym(name) = var else {
        return Ok(node.clone());
    };
    let ctx = new_context(settings);
    declare(&ctx, node, settings)?;
    let body = to_ex(&ctx, body, settings)?;
    let var = ctx.symbol(name.as_str());
    let result = match bounds {
        None => body.integrate(&var),
        Some((lo, hi)) => {
            let lo = to_ex(&ctx, lo, settings)?;
            let hi = to_ex(&ctx, hi, settings)?;
            body.integrate_definite(&var, &lo, &hi)
        }
    };
    finish(node, &result)
}

/// Converts one subexpression to a symplex expression in `ctx`, trig arguments in radians as in
/// the Simplify pipeline.
fn to_ex(ctx: &Context, expr: &Expr, settings: &EvalSettings) -> Result<Ex, EngineError> {
    let tree = to_tree(&to_radians(expr, settings))?;
    Ok(ctx.from_tree(&tree))
}

/// Converts a computed result back to our AST. A result that still contains a `Diff` or
/// `Integral` node is an unevaluated form, so the original node is kept instead.
fn finish(node: &Expr, result: &Ex) -> Result<Expr, EngineError> {
    let expr = from_tree(&result.to_tree())?;
    if has_calculus_node(&expr) {
        Ok(node.clone())
    } else {
        Ok(expr)
    }
}

/// Whether `expr` contains a `Diff` or `Integral` node anywhere.
fn has_calculus_node(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Diff | Head::Integral, _) => true,
        Expr::Node(_, children) => children.iter().any(has_calculus_node),
        _ => false,
    }
}
