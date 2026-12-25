//! The shared guard against deciding a `piecewise` condition with an undefined side.
//!
//! A condition such as `0/0 = 0/0` has no truth value: a side converts to NaN, which no
//! relation decides, yet symplex's own equality holds on structurally identical values, NaN
//! included — it would decide `nan = nan` and drop the case. Every operation that hands an
//! expression to symplex therefore keeps a `piecewise` holding such a condition away from it:
//! [`holds_undefined`] detects the case, [`decide`] decides a condition between numbers, and
//! [`map_held`] maps an expression past the held nodes to the operation's own work —
//! [`map_held_flattened`] also flattens the rebuilt groups — so only the parts with nothing
//! held reach symplex.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::names::is_piecewise_function;
use acas_expr::{Expr, Head};

use crate::context::{declared_context, has_free_variable, to_ex};
use crate::present::flatten_groups;

/// Whether `expr` is or contains a `piecewise` with a condition that has an undefined side —
/// a side that converts to NaN (see [`super::check::is_undefined`]), which no relation
/// decides.
pub(crate) fn holds_undefined(expr: &Expr, settings: &EvalSettings) -> bool {
    let undefined = |condition: &Expr| {
        let Expr::Node(head, sides) = condition else {
            return false;
        };
        head.is_relation()
            && declared_context(condition, settings).is_ok_and(|ctx| {
                sides
                    .iter()
                    .any(|side| to_ex(&ctx, side).is_ok_and(|ex| super::check::is_undefined(&ex)))
            })
    };
    expr.any(|node| {
        matches!(node, Expr::Node(head, args)
            if is_piecewise_head(head)
                && args.iter().skip(1).step_by(2).any(undefined))
    })
}

/// Whether a condition between numbers holds; `None` when it has a free variable or Check
/// cannot tell.
pub(crate) fn decide(condition: &Expr, settings: &EvalSettings) -> Option<bool> {
    if has_free_variable(condition) {
        return None;
    }
    match super::check::decide(condition, settings).ok()? {
        super::check::Verdict::True => Some(true),
        super::check::Verdict::False => Some(false),
        super::check::Verdict::Undecided(_) => None,
    }
}

/// Whether `head` is the `piecewise` function's.
pub(crate) fn is_piecewise_head(head: &Head) -> bool {
    matches!(head, Head::Fn(name) if is_piecewise_function(name.as_str()))
}

/// Maps `expr` past every node that holds a `piecewise` with an undefined condition: a part
/// with nothing held goes to `f`; a held `piecewise` is resolved (see [`resolve_piecewise`],
/// with the values mapped through this same map); any other held node keeps its head with its
/// children mapped. Conditions never reach `f` — they are left exactly as typed.
pub(crate) fn map_held(
    expr: &Expr,
    settings: &EvalSettings,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    if !holds_undefined(expr, settings) {
        return f(expr);
    }
    map_held_inner(expr, settings, f)
}

/// [`map_held`] with the result flattened: a part with nothing held goes to `f` whole, as `f`
/// returns it; a held node is mapped past and the result flattened. The map rebuilds same-head
/// groups nested, and [`present`](crate::present::present) would reorder what the map placed in
/// place — an echo of `f` included — so only the groups are flattened (see
/// [`crate::present::flatten_groups`]).
pub(crate) fn map_held_flattened(
    expr: &Expr,
    settings: &EvalSettings,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    if !holds_undefined(expr, settings) {
        return f(expr);
    }
    map_held_inner(expr, settings, f).map(flatten_groups)
}

/// The map of [`map_held`] on a node already known to hold an undefined condition, so the test
/// is not run on it again.
fn map_held_inner(
    expr: &Expr,
    settings: &EvalSettings,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    match expr {
        Expr::Node(head, _) if is_piecewise_head(head) => {
            resolve_piecewise(expr, settings, &|value| map_held(value, settings, f))
        }
        Expr::Node(head, children) => {
            let children = children
                .iter()
                .map(|child| map_held(child, settings, f))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::Node(head.clone(), children))
        }
        // A leaf holds no `piecewise`, so [`map_held`]'s test already sent it to `f`.
        leaf => f(leaf),
    }
}

/// Resolves the `piecewise` call `node`: the leading conditions decided in order, the first one
/// true — with every earlier one false — selecting its value, and all false selecting the
/// `else` value; an undecided condition leaves the call standing, its values (the even-indexed
/// arguments, the `else` value included) mapped through `f` and its conditions left exactly as
/// typed. Conditions are decided, never mapped: a condition simplified to a truth value does
/// not convert back to a condition. A leaf, which holds no call, is returned unchanged.
pub(crate) fn resolve_piecewise(
    node: &Expr,
    settings: &EvalSettings,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    let Expr::Node(head, args) = node else {
        return Ok(node.clone());
    };
    let (pairs, otherwise) = args.as_chunks::<2>();
    let mut open = false;
    for [value, condition] in pairs {
        match decide(condition, settings) {
            Some(true) => return f(value),
            Some(false) => {}
            // No later condition selects a value once one is undecided.
            None => {
                open = true;
                break;
            }
        }
    }
    if !open {
        return match otherwise {
            [value] => f(value),
            _ => Ok(node.clone()),
        };
    }
    let args = args
        .iter()
        .enumerate()
        .map(|(i, arg)| if i % 2 == 0 { f(arg) } else { Ok(arg.clone()) })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Expr::Node(head.clone(), args))
}
