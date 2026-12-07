//! The calculus pass of Simplify's walk: `Diff`, `Integral`, `Limit`, `Taylor`, `Sum` and
//! `Product` nodes (implementation-plan P4.17a–c; derive-reference §7). Every other node passes
//! through unchanged.

use acas_engine::{Capability, EngineError, EvalSettings};
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use symplex::context::Context;
use symplex::expr::Ex;

use crate::context::{declared_context, from_ex, to_ex};
use crate::to_tree::MAX_DIFF_ORDER;

/// Evaluates the calculus nodes of `expr` in a fresh symplex
/// context (the children are already evaluated: Simplify's walk is bottom-up). A node symplex
/// cannot evaluate — an integral with no closed form, a divergent limit, a series it cannot
/// compute — stays as it was.
pub(crate) fn eval(expr: Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    match &expr {
        Expr::Node(Head::Diff, children) => eval_diff(&expr, children, settings),
        Expr::Node(Head::Integral, children) => eval_integral(&expr, children, settings),
        Expr::Node(Head::Limit, children) => eval_limit(&expr, children, settings),
        Expr::Node(Head::Taylor, children) => eval_taylor(&expr, children, settings),
        Expr::Node(Head::Sum, children) => eval_sum_or_product(&expr, children, true, settings),
        Expr::Node(Head::Product, children) => {
            eval_sum_or_product(&expr, children, false, settings)
        }
        _ => Ok(expr),
    }
}

/// What this pass adds to the engine's capabilities: nothing for now.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}

/// `Diff [f, x, n]`: the `n`th derivative of `f` with respect to `x` (`n = 0` is `f` itself). A
/// variable that is not a symbol, or a negative order, stays unchanged; an order above
/// [`MAX_DIFF_ORDER`] — including one too big for a `u64` — is refused (ADR 0030 §3,
/// implementation-plan R2a).
fn eval_diff(node: &Expr, children: &[Expr], settings: &EvalSettings) -> Result<Expr, EngineError> {
    let [body, var, order] = children else {
        return Ok(node.clone());
    };
    let (Expr::Sym(name), Expr::Int(n)) = (var, order) else {
        return Ok(node.clone());
    };
    if n.sign() == Sign::Minus {
        return Ok(node.clone());
    }
    let order = u32::try_from(n).map_err(|_| order_above_cap())?;
    if order > MAX_DIFF_ORDER {
        return Err(order_above_cap());
    }
    let Some(n) = usize::try_from(order).ok() else {
        return Err(order_above_cap());
    };
    if n == 0 {
        return Ok(body.clone());
    }
    let (ctx, parts) = setup(node, &[body], settings)?;
    let result = parts[0].diff_n(&ctx.symbol(name.as_str()), n);
    finish(node, &result)
}

/// The refusal of a derivative order above [`MAX_DIFF_ORDER`]: same message whether the order
/// just misses the cap or does not fit a `u32` at all.
fn order_above_cap() -> EngineError {
    EngineError::Unsupported(format!("derivative order above {MAX_DIFF_ORDER}"))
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
    let parts: &[&Expr] = match bounds {
        None => &[body],
        Some((lo, hi)) => &[body, lo, hi],
    };
    let (ctx, parts) = setup(node, parts, settings)?;
    let var = ctx.symbol(name.as_str());
    let result = match bounds {
        None => parts[0].integrate(&var),
        Some(_) => parts[0].integrate_definite(&var, &parts[1], &parts[2]),
    };
    finish(node, &result)
}

/// Which side of the point a `Limit` node approaches from.
enum LimitSide {
    /// The two-sided limit: both sides must agree.
    Both,
    /// `x → p⁻`.
    Left,
    /// `x → p⁺`.
    Right,
}

/// `Limit [f, x, p]`: the two-sided limit of `f` as `x` approaches `p` (`p` may be infinite).
/// `Limit [f, x, p, dir]` with `dir` the symbol `left` or `right`: the one-sided limit from that
/// side. A variable that is not a symbol, or any other direction, stays unchanged. A limit
/// symplex cannot compute (the two sides differ, the limit oscillates) comes back unevaluated
/// and the node is kept.
fn eval_limit(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let (body, var, point, side) = match children {
        [body, var, point] => (body, var, point, LimitSide::Both),
        [body, var, point, Expr::Sym(dir)] => match dir.as_str() {
            "left" => (body, var, point, LimitSide::Left),
            "right" => (body, var, point, LimitSide::Right),
            _ => return Ok(node.clone()),
        },
        _ => return Ok(node.clone()),
    };
    let Expr::Sym(name) = var else {
        return Ok(node.clone());
    };
    let (ctx, parts) = setup(node, &[body, point], settings)?;
    let var = ctx.symbol(name.as_str());
    let result = match side {
        LimitSide::Both => parts[0].limit(&var, &parts[1]),
        LimitSide::Left => parts[0].limit_left(&var, &parts[1]),
        LimitSide::Right => parts[0].limit_right(&var, &parts[1]),
    };
    finish(node, &result)
}

/// `Taylor [f, x, p, n]` with a non-negative integer degree `n`: the Taylor polynomial of `f`
/// about `p` up to degree `n`, which symplex computes as the series of exclusive order `n + 1`
/// (simplified, so the order term is gone). A variable that is not a symbol, or a degree that is
/// not a non-negative integer fitting the engine's `u32` order, stays unchanged. A series
/// symplex cannot compute comes back with its order term and the node is kept.
fn eval_taylor(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [body, var, point, degree] = children else {
        return Ok(node.clone());
    };
    let (Expr::Sym(name), Expr::Int(n)) = (var, degree) else {
        return Ok(node.clone());
    };
    if n.sign() == Sign::Minus {
        return Ok(node.clone());
    }
    let Some(order) = u32::try_from(n + BigInt::from(1)).ok() else {
        return Ok(node.clone());
    };
    let (ctx, parts) = setup(node, &[body, point], settings)?;
    let var = ctx.symbol(name.as_str());
    let result = parts[0].series(&var, &parts[1], order).simplify();
    finish(node, &result)
}

/// `Sum [f, k, a, b]` (`is_sum`) or `Product [f, k, a, b]`: symplex's `summation` or
/// `product_over` of `f` for `k` from `a` to `b`, either bound possibly infinite. An index that
/// is not a symbol stays unchanged; what symplex cannot compute comes back unevaluated and the
/// node is kept.
fn eval_sum_or_product(
    node: &Expr,
    children: &[Expr],
    is_sum: bool,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [body, Expr::Sym(name), lower, upper] = children else {
        return Ok(node.clone());
    };
    let (ctx, parts) = setup(node, &[body, lower, upper], settings)?;
    let var = ctx.symbol(name.as_str());
    let result = if is_sum {
        parts[0].summation(&var, &parts[1], &parts[2])
    } else {
        parts[0].product_over(&var, &parts[1], &parts[2])
    };
    finish(node, &result)
}

/// The shared start of every calculus evaluation: a fresh context with `node`'s free variables
/// declared (see [`declared_context`]), and `parts` converted in it (see [`to_ex`]).
fn setup(
    node: &Expr,
    parts: &[&Expr],
    settings: &EvalSettings,
) -> Result<(Context, Vec<Ex>), EngineError> {
    let ctx = declared_context(node, settings)?;
    let converted = parts
        .iter()
        .map(|part| to_ex(&ctx, part, settings))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((ctx, converted))
}

/// Converts a computed result back to our AST. A result that still contains a calculus node
/// (`Diff`, `Integral`, `Limit`, `Taylor`, `Sum` or `Product` — for a limit an unevaluated `Limit` form, for a
/// series the remaining order term) is an unevaluated result, so the original node is kept
/// instead.
fn finish(node: &Expr, result: &Ex) -> Result<Expr, EngineError> {
    let expr = from_ex(result)?;
    if has_calculus_node(&expr) {
        Ok(node.clone())
    } else {
        Ok(expr)
    }
}

/// Whether `expr` contains a calculus node anywhere (a binder head, see [`Head::is_binder`]).
fn has_calculus_node(expr: &Expr) -> bool {
    match expr {
        Expr::Node(head, _) if head.is_binder() => true,
        Expr::Node(_, children) => children.iter().any(has_calculus_node),
        _ => false,
    }
}
