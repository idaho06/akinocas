//! The building commands: they
//! build the unevaluated node from the highlighted expression — decoded from the submitted
//! form's argument values, or from the command's argument defaults (which come from the
//! registry's [`ArgSpec`](crate::spec::ArgSpec)s via [`default_args`](crate::args::default_args))
//! for the runs without a form — and append it at once; no engine job, the
//! engine evaluates it later when a Simplify runs on it.

use std::collections::BTreeMap;

use acas_expr::build::{func, int, neg, node, pow, sym, transpose};
use acas_expr::{Expr, Head, ParseErrorKind, parse_canonical, print_canonical, substitute};
use acas_session::ArgValue;

use crate::args::{expr as arg_expr, int as arg_int, text as arg_text, var};

/// The id of the Substitute command (`algebra.substitute`): the one building command
/// referenced outside its dispatch — the submit's run on a part.
pub(crate) const SUBSTITUTE_ID: &str = "algebra.substitute";

/// The tree a saved session reads `built` back as; the parser's error when it refuses the text.
/// A tree built outside the parser is stored in this form, so that a saved session loads again.
pub(crate) fn as_reloaded(built: &Expr) -> Result<Expr, ParseErrorKind> {
    parse_canonical(&print_canonical(built)).map_err(|err| err.kind)
}

/// Builds the expression of the building command `id` from the target expression — taken out
/// of `f` by value — decoded from the arguments `args` (a submitted form's values, or the
/// command's defaults, from [`default_args`](crate::args::default_args)); `None` when `id` is
/// not a building command or an argument is missing, in which case `f` is left in place.
pub(crate) fn build_expr(
    id: &str,
    f: &mut Option<Expr>,
    args: &BTreeMap<String, ArgValue>,
) -> Option<Expr> {
    let built = match id {
        "calculus.diff" => {
            let order = count(args, "order")?;
            let v = var(args);
            node(Head::Diff, vec![f.take()?, sym(v.as_str()), int(order)])
        }
        "calculus.integrate" => integrate(f, args)?,
        "calculus.limit" => limit(f, args)?,
        "calculus.taylor" => taylor(f, args)?,
        "calculus.sum" => bounds(Head::Sum, f, args)?,
        "calculus.product" => bounds(Head::Product, f, args)?,
        "matrix.det" => func("det", vec![f.take()?]),
        "matrix.inverse" => pow(f.take()?, neg(int(1))),
        "matrix.transpose" => transpose(f.take()?),
        "matrix.eigen" => func("eigenvalues", vec![f.take()?]),
        "matrix.eigenvectors" => func("eigenvectors", vec![f.take()?]),
        "matrix.rref" => func("row_reduce", vec![f.take()?]),
        "matrix.rank" => func("rank", vec![f.take()?]),
        "matrix.nullspace" => func("nullspace", vec![f.take()?]),
        "matrix.adjugate" => func("adjugate", vec![f.take()?]),
        SUBSTITUTE_ID => substitute_pairs(f, args)?,
        _ => return None,
    };
    Some(built)
}

/// `substitute(f, pairs)`: with a `part` and a `value` argument (Substitute run on a selected
/// part), the one pair `(part, value)` — every subtree equal to the part is replaced; otherwise
/// one pair `(sym(v), value)` per `sub:<v>` argument holding an `Expr` (Substitute on a whole
/// entry, a `#k` or a typed expression). No pair leaves `f` unchanged. The result is not
/// simplified (Ctrl+Enter simplifies it through the `then` path).
fn substitute_pairs(f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let f = f.take()?;
    let pairs = match (arg_expr(args, "part"), arg_expr(args, "value")) {
        (Some(part), Some(value)) => vec![(part.clone(), value.clone())],
        _ => args
            .iter()
            .filter_map(|(name, value)| {
                let var = name.strip_prefix("sub:")?;
                let ArgValue::Expr(value) = value else {
                    return None;
                };
                Some((sym(var), value.clone()))
            })
            .collect(),
    };
    Some(substitute(&f, &pairs))
}

/// `int(f, v)` — `int(f, v, a, b)` when both bounds are present: the (in)definite integral of
/// `f` in its variable.
fn integrate(f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let v = sym(var(args).as_str());
    let f = f.take()?;
    let children = match (arg_expr(args, "lower"), arg_expr(args, "upper")) {
        (Some(lower), Some(upper)) => vec![f, v, lower.clone(), upper.clone()],
        _ => vec![f, v],
    };
    Some(node(Head::Integral, children))
}

/// `lim(f, v, p)` — one-sided when the direction is Left or Right: the limit of `f` in its
/// variable at the point.
fn limit(f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let v = sym(var(args).as_str());
    let point = arg_expr(args, "point")?.clone();
    let direction = arg_text(args, "direction");
    let f = f.take()?;
    let mut children = vec![f, v, point];
    match direction {
        Some("Left") => children.push(sym("left")),
        Some("Right") => children.push(sym("right")),
        _ => {}
    }
    Some(node(Head::Limit, children))
}

/// `taylor(f, v, p, n)`: the Taylor polynomial of `f` in its variable at the point, to the
/// degree.
fn taylor(f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let v = sym(var(args).as_str());
    let point = arg_expr(args, "point")?.clone();
    let degree = count(args, "degree")?;
    let f = f.take()?;
    Some(node(Head::Taylor, vec![f, v, point, int(degree)]))
}

/// `head(f, v, a, b)`: the sum or product of `f` in its variable from the lower to the upper
/// bound.
fn bounds(head: Head, f: &mut Option<Expr>, args: &BTreeMap<String, ArgValue>) -> Option<Expr> {
    let v = sym(var(args).as_str());
    let lower = arg_expr(args, "lower")?.clone();
    let upper = arg_expr(args, "upper")?.clone();
    let f = f.take()?;
    Some(node(head, vec![f, v, lower, upper]))
}

/// The `Int` argument `name` as a `u64` for [`int`]; `None` when it is missing or negative.
fn count(args: &BTreeMap<String, ArgValue>, name: &str) -> Option<u64> {
    u64::try_from(arg_int(args, name)?).ok()
}
