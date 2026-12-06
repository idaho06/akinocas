//! The building commands (the Calculus and Matrix menus; ADR 0026 §8): they build the
//! unevaluated node from the highlighted expression — decoded from the submitted form's
//! argument values, or from the command's argument defaults (which come from the registry's
//! [`ArgSpec`](crate::spec::ArgSpec)s via [`default_args`](crate::args::default_args)) for the
//! runs without a form — and append it at once; no engine job, the
//! engine evaluates it later when a Simplify runs on it (D20).

use std::collections::BTreeMap;

use acas_expr::build::{func, int, neg, node, pow, sym};
use acas_expr::{Expr, Head};
use acas_session::ArgValue;

use crate::args::{expr as arg_expr, int as arg_int, text as arg_text, var};

/// Builds the expression of the building command `id` from the target expression — taken out
/// of `f` by value — decoded from the arguments `args` (a submitted form's values, or the
/// command's defaults, from [`default_args`](crate::args::default_args)); `None` when `id` is
/// not a building command, in which case `f` is left in place.
pub(crate) fn build_expr(
    id: &str,
    f: &mut Option<Expr>,
    args: &BTreeMap<String, ArgValue>,
) -> Option<Expr> {
    let built = match id {
        "calculus.diff" => node(
            Head::Diff,
            vec![
                f.take()?,
                sym(var(args).as_str()),
                int(count(args, "order")?),
            ],
        ),
        "calculus.integrate" => integrate(f, args)?,
        "calculus.limit" => limit(f, args)?,
        "calculus.taylor" => taylor(f, args)?,
        "calculus.sum" => bounds(Head::Sum, f, args)?,
        "calculus.product" => bounds(Head::Product, f, args)?,
        "matrix.det" => func("det", vec![f.take()?]),
        "matrix.inverse" => pow(f.take()?, neg(int(1))),
        "matrix.transpose" => func("transpose", vec![f.take()?]),
        "matrix.eigen" => func("eigenvalues", vec![f.take()?]),
        "matrix.rref" => func("row_reduce", vec![f.take()?]),
        _ => return None,
    };
    Some(built)
}

/// `int(f, v)` — `int(f, v, a, b)` when both bounds are present: the (in)definite integral of
/// `f` in its variable.
fn integrate(f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let f = f.take()?;
    let v = sym(var(args).as_str());
    let children = match (arg_expr(args, "lower"), arg_expr(args, "upper")) {
        (Some(lower), Some(upper)) => vec![f, v, lower.clone(), upper.clone()],
        _ => vec![f, v],
    };
    Some(node(Head::Integral, children))
}

/// `lim(f, v, p)` — one-sided when the direction is Left or Right: the limit of `f` in its
/// variable at the point.
fn limit(f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let f = f.take()?;
    let mut children = vec![f, sym(var(args).as_str()), arg_expr(args, "point")?.clone()];
    match arg_text(args, "direction") {
        Some("Left") => children.push(sym("left")),
        Some("Right") => children.push(sym("right")),
        _ => {}
    }
    Some(node(Head::Limit, children))
}

/// `taylor(f, v, p, n)`: the Taylor polynomial of `f` in its variable at the point, to the
/// degree.
fn taylor(f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let f = f.take()?;
    Some(node(
        Head::Taylor,
        vec![
            f,
            sym(var(args).as_str()),
            arg_expr(args, "point")?.clone(),
            int(count(args, "degree")?),
        ],
    ))
}

/// `head(f, v, a, b)`: the sum or product of `f` in its variable from the lower to the upper
/// bound.
fn bounds(head: Head, f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let f = f.take()?;
    Some(node(
        head,
        vec![
            f,
            sym(var(args).as_str()),
            arg_expr(args, "lower")?.clone(),
            arg_expr(args, "upper")?.clone(),
        ],
    ))
}

/// The `Int` argument `name` as a `u64` for [`int`]; `None` when it is missing or negative.
fn count(args: &BTreeMap<String, ArgValue>, name: &str) -> Option<u64> {
    u64::try_from(arg_int(args, name)?).ok()
}
