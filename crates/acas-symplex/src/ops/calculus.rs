//! The calculus pass of Simplify's walk: `Diff`, `Integral`, `Limit`, `Taylor`, `Sum` and
//! `Product` nodes. A node whose body is a vector or a matrix maps over the body's elements
//! (a matrix through its row vectors), keeping the body's head and shape; every other node
//! passes through unchanged.

use acas_engine::{Capability, EngineError, EvalSettings};
use acas_expr::build::{add, int, neg};
use acas_expr::names::is_piecewise_function;
use acas_expr::substitute;
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use symplex::context::Context;
use symplex::expr::Ex;

use super::matrix::is_matrix;
use crate::context::{declared_context, from_ex, to_ex};
use crate::to_tree::{MAX_DIFF_ORDER, order_above_cap_message};

/// Evaluates the calculus nodes of `expr` in a fresh symplex context (the children are
/// already evaluated: Simplify's walk is bottom-up). A node whose body is a vector or a matrix
/// is mapped element by element (see [`eval_elementwise`]). A node symplex cannot evaluate — an
/// integral with no closed form, a divergent limit, a series it cannot compute — stays as it
/// was.
pub(crate) fn eval(expr: Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    match &expr {
        Expr::Node(head, children)
            if head.is_binder() && children.first().is_some_and(is_matrix) =>
        {
            eval_elementwise(&expr, head, children, settings)
        }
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

/// What this pass adds to the engine's capabilities: nothing.
pub(crate) fn capabilities() -> Vec<Capability> {
    Vec::new()
}

/// A calculus node whose body (child 0) is a vector or a matrix, mapped element by element:
/// every element of the body becomes the body of the same node (same head, same other
/// children), evaluated recursively — so a matrix maps entry by entry through its row vectors
/// and a vector inside a vector maps too — and the results keep the body's head and shape. An
/// element the command cannot evaluate stays as the command applied to that element.
fn eval_elementwise(
    node: &Expr,
    head: &Head,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let Some(Expr::Node(body_head, elements)) = children.first() else {
        return Ok(node.clone());
    };
    let name = command_name(head);
    let mut results = Vec::with_capacity(elements.len());
    for (index, element) in elements.iter().enumerate() {
        // Only the trailing children are copied: the body is replaced by the element.
        let element_children = std::iter::once(element.clone())
            .chain(children[1..].iter().cloned())
            .collect();
        let element_node = Expr::Node(head.clone(), element_children);
        // A list element maps again inside, where the failing element is named at that inner
        // level, so only a plain element's error gets this level's index.
        let result = eval(element_node, settings).map_err(|error| {
            if is_matrix(element) {
                error
            } else {
                element_error(name, index + 1, error)
            }
        })?;
        results.push(result);
    }
    Ok(Expr::Node(body_head.clone(), results))
}

/// The command name of a calculus head, for naming a failing element: `diff`, `int`, `lim`,
/// `taylor`, `sum`, `prod`.
fn command_name(head: &Head) -> &'static str {
    match head {
        Head::Diff => "diff",
        Head::Integral => "int",
        Head::Limit => "lim",
        Head::Taylor => "taylor",
        Head::Sum => "sum",
        Head::Product => "prod",
        _ => "calculus",
    }
}

/// Names the failing element in a calculus command's `Unsupported` or `Math` message:
/// `diff: element 1: <m>`. Only a plain element's error reaches this — a nested list's error
/// already names the innermost element — and every other error kind passes through unchanged.
fn element_error(name: &str, index: usize, error: EngineError) -> EngineError {
    let prefix = format!("{name}: element {index}: ");
    match error {
        EngineError::Unsupported(m) => EngineError::Unsupported(format!("{prefix}{m}")),
        EngineError::Math(m) => EngineError::Math(format!("{prefix}{m}")),
        other => other,
    }
}

/// `Diff [f, x, n]`: the `n`th derivative of `f` with respect to `x` (`n = 0` is `f` itself). A
/// variable that is not a symbol, or a negative order, stays unchanged; an order above
/// [`MAX_DIFF_ORDER`], however large, is refused.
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
    let n = order as usize;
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
    EngineError::Unsupported(order_above_cap_message())
}

/// `Integral [f, x]` or `[f, x, a, b]`: the indefinite, respectively definite, integral of `f`
/// with respect to `x` (the bounds may be infinite). A variable that is not a symbol stays
/// unchanged. An indefinite integral whose answer carries a `piecewise` with a `ln` in a value
/// after the first is anchored at `x = 1` (see [`anchor_at_one`]); a definite integral is not.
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
    let var_symbol = Expr::Sym(name.clone());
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
    let expr = finish(node, &result)?;
    Ok(match bounds {
        None => anchor_at_one(&expr, &var_symbol),
        Some(_) => expr,
    })
}

/// Anchors a piecewise antiderivative at `x = 1` when a value of a branch after the first
/// (the 3rd, 5th, … argument, the `else` value included) contains a `ln` call: every value `v` of
/// that piecewise becomes `v - v[x := 1]`, its conditions staying unchanged. The antiderivative
/// that vanishes at `x = 1` keeps the case split continuous at the special parameter — the limit
/// of `(x^(n+1) - 1)/(n + 1)` as `n → -1` is `ln(x)`. The answer is walked for piecewise calls,
/// because symplex factors a constant out (`int(c*x^n, x)` answers `c*piecewise(…)`); a
/// piecewise nested in a value of another piecewise is a value like any other, not walked as a
/// piecewise. A `ln` only in the first (generic) value, a piecewise whose later values have no
/// `ln`, and a non-piecewise answer pass through unchanged; symplex simplifies the anchored
/// result afterwards, so `1^(n+1)` and `ln(1)` fold there, not here.
fn anchor_at_one(expr: &Expr, var: &Expr) -> Expr {
    if let Expr::Node(Head::Fn(name), args) = expr
        && is_piecewise_function(name.as_str())
    {
        // The values sit at the even indices (the 1st, 3rd, … argument); those after the first
        // are the indices 2, 4, ….
        if !args.iter().skip(2).step_by(2).any(contains_ln) {
            return expr.clone();
        }
        let anchored = args
            .iter()
            .enumerate()
            .map(|(index, arg)| {
                if index % 2 == 0 {
                    let at_one = substitute(arg, &[(var.clone(), int(1))]);
                    add(vec![arg.clone(), neg(at_one)])
                } else {
                    arg.clone()
                }
            })
            .collect();
        return Expr::Node(Head::Fn(name.clone()), anchored);
    }
    match expr {
        Expr::Node(head, children) => Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| anchor_at_one(child, var))
                .collect(),
        ),
        _ => expr.clone(),
    }
}

/// Whether `expr` contains a call of the function `ln` (`Head::Fn` named `ln`) anywhere in its
/// tree; a `ln` inside a value nested in a nested piecewise counts too.
fn contains_ln(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) if name.as_str() == "ln" => true,
        Expr::Node(_, children) => children.iter().any(contains_ln),
        _ => false,
    }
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
