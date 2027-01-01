//! The shared guard against deciding a `piecewise` condition with an undefined side, and
//! against handing a list where a scalar is expected to symplex.
//!
//! A condition such as `0/0 = 0/0` has no truth value: a side converts to NaN, which no
//! relation decides, yet symplex's own equality holds on structurally identical values, NaN
//! included — it would decide `nan = nan` and drop the case. Every operation that hands an
//! expression to symplex therefore keeps a `piecewise` holding such a condition away from it:
//! [`holds_undefined`] detects the case, [`decide`] decides a condition between numbers, and
//! [`map_held`] maps an expression past the held nodes to the operation's own work, so only
//! the parts with nothing held reach symplex. [`map_unevaluable_flattened`] widens the guard
//! to nodes holding a list where a scalar is expected (see [`super::matrix::holds_list`]) and
//! flattens the rebuilt groups.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::names::is_piecewise_function;
use acas_expr::{Expr, Head};

use crate::context::{declared_context, has_free_variable, to_ex};
use crate::present::flatten_groups;

/// The relations of a condition: a relation itself, the two relations of a chain (`a < x < b`
/// is `a < x` and `x < b`, a closed end as `≤`), and the relations of every child of an
/// `And`/`Or`, recursively.
pub(crate) fn relations_of(condition: &Expr) -> Vec<Expr> {
    match condition {
        Expr::Node(Head::Chain(kind), children) => {
            let [a, mid, b] = children.as_slice() else {
                return vec![condition.clone()];
            };
            let lower_head = if kind.lower_closed() {
                Head::Le
            } else {
                Head::Lt
            };
            let upper_head = if kind.upper_closed() {
                Head::Le
            } else {
                Head::Lt
            };
            vec![
                Expr::Node(lower_head, vec![a.clone(), mid.clone()]),
                Expr::Node(upper_head, vec![mid.clone(), b.clone()]),
            ]
        }
        Expr::Node(Head::And | Head::Or, children) => {
            children.iter().flat_map(relations_of).collect()
        }
        _ => vec![condition.clone()],
    }
}

/// Whether `node` is a `piecewise` call with a condition that has an undefined side — a side
/// of one of its relations that converts to NaN (see [`super::check::is_undefined`]), which no
/// relation decides.
fn node_holds_undefined(node: &Expr, settings: &EvalSettings) -> bool {
    let undefined = |condition: &Expr| {
        relations_of(condition).iter().any(|relation| {
            let Expr::Node(head, sides) = relation else {
                return false;
            };
            head.is_relation()
                && declared_context(relation, settings).is_ok_and(|ctx| {
                    sides.iter().any(|side| {
                        to_ex(&ctx, side).is_ok_and(|ex| super::check::is_undefined(&ex))
                    })
                })
        })
    };
    matches!(node, Expr::Node(head, args)
        if is_piecewise_head(head)
            && args.iter().skip(1).step_by(2).any(undefined))
}

/// Whether `expr` is or contains a `piecewise` call with an undefined condition.
pub(crate) fn holds_undefined(expr: &Expr, settings: &EvalSettings) -> bool {
    expr.any(|node| node_holds_undefined(node, settings))
}

/// Whether a condition between numbers holds; `None` when it has a free variable or Check
/// cannot tell. An `And`/`Or` node combines the verdicts of its children (see
/// [`super::combine_verdicts`]), a chain is the `And` of its relations, and any other condition
/// is decided by Check.
pub(crate) fn decide(condition: &Expr, settings: &EvalSettings) -> Option<bool> {
    if has_free_variable(condition) {
        return None;
    }
    match condition {
        Expr::Node(head @ (Head::And | Head::Or), children) => {
            super::combine_verdicts(head, children.iter().map(|child| decide(child, settings)))
        }
        Expr::Node(Head::Chain(_), _) => {
            let relations = relations_of(condition);
            super::combine_verdicts(
                &Head::And,
                relations.iter().map(|relation| decide(relation, settings)),
            )
        }
        _ => match super::check::decide(condition, settings).ok()? {
            super::check::Verdict::True => Some(true),
            super::check::Verdict::False => Some(false),
            // A condition decided here holds no free variable (see the guard above), so a
            // verdict that names values or pieces cannot occur; like an undecided verdict, it
            // reads as None.
            super::check::Verdict::TrueWhere(_)
            | super::check::Verdict::TrueOn { .. }
            | super::check::Verdict::Undecided(_) => None,
        },
    }
}

/// Whether `head` is the `piecewise` function's.
pub(crate) fn is_piecewise_head(head: &Head) -> bool {
    matches!(head, Head::Fn(name) if is_piecewise_function(name.as_str()))
}

/// Whether any value argument of a `piecewise` call with arguments `args` — the even-indexed
/// ones, the `else` value included — holds a list (see [`super::matrix::holds_list`]).
pub(crate) fn values_hold_list(args: &[Expr]) -> bool {
    args.iter().step_by(2).any(super::matrix::holds_list)
}

/// The guard a map keeps symplex away from: what its test detects, and whether a list node is
/// kept whole.
#[derive(Clone, Copy)]
enum Held {
    /// A `piecewise` with an undefined condition (see [`holds_undefined`]); a vector or matrix
    /// node is mapped into like any other node.
    Undefined,
    /// Also a list where a scalar is expected (see [`holds_unevaluable`]); a vector or matrix
    /// node is kept whole — its entries are part of a list no symplex conversion can take, not
    /// independent scalar expressions.
    Unevaluable,
}

impl Held {
    /// Whether `expr` holds a node this guard keeps away from symplex.
    fn holds(self, expr: &Expr, settings: &EvalSettings) -> bool {
        match self {
            Held::Undefined => holds_undefined(expr, settings),
            Held::Unevaluable => holds_unevaluable(expr, settings),
        }
    }

    /// Whether a vector or matrix node is kept whole rather than mapped into.
    fn keeps_lists_whole(self) -> bool {
        matches!(self, Held::Unevaluable)
    }
}

/// Whether `expr` holds a node that no symplex conversion can take: a vector or matrix node
/// anywhere (see [`super::matrix::holds_list`]) or a `piecewise` with an undefined condition
/// (see [`holds_undefined`]). Both tests share one walk, since the map runs this test at every
/// node it descends into.
fn holds_unevaluable(expr: &Expr, settings: &EvalSettings) -> bool {
    expr.any(|node| super::matrix::is_matrix(node) || node_holds_undefined(node, settings))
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
    map_past(expr, settings, f, Held::Undefined)
}

/// [`map_held`] widened to the nodes no symplex conversion can take (see [`holds_unevaluable`]),
/// with the result flattened: a part with nothing held goes to `f` whole, as `f` returns it; a
/// held node is mapped past and the result flattened. A vector or matrix node is kept whole,
/// its entries not mapped independently. The map rebuilds same-head groups nested, and
/// [`present`](crate::present::present) would reorder what the map placed in place — an echo of
/// `f` included — so only the groups are flattened (see [`crate::present::flatten_groups`]).
pub(crate) fn map_unevaluable_flattened(
    expr: &Expr,
    settings: &EvalSettings,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    if !Held::Unevaluable.holds(expr, settings) {
        return f(expr);
    }
    map_past_inner(expr, settings, f, Held::Unevaluable).map(flatten_groups)
}

/// The shared map under the guard `held`: a part with nothing held goes to `f`; a held
/// `piecewise` is resolved (see [`resolve_piecewise`], with the values mapped through this
/// same map); any other held node keeps its head with its children mapped — a vector or matrix
/// node kept whole when the guard widens to lists. Conditions never reach `f` — they are left
/// exactly as typed.
fn map_past(
    expr: &Expr,
    settings: &EvalSettings,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
    held: Held,
) -> Result<Expr, EngineError> {
    if !held.holds(expr, settings) {
        return f(expr);
    }
    map_past_inner(expr, settings, f, held)
}

/// The map of [`map_past`] on a node already known to hold a guarded node, so the test is not
/// run on it again.
fn map_past_inner(
    expr: &Expr,
    settings: &EvalSettings,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
    held: Held,
) -> Result<Expr, EngineError> {
    match expr {
        Expr::Node(head, _) if is_piecewise_head(head) => {
            resolve_piecewise(expr, settings, &|value| map_past(value, settings, f, held))
        }
        Expr::Node(Head::Vector | Head::Matrix, _) if held.keeps_lists_whole() => Ok(expr.clone()),
        Expr::Node(head, children) => {
            let children = children
                .iter()
                .map(|child| map_past(child, settings, f, held))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::Node(head.clone(), children))
        }
        // A leaf holds no `piecewise` and no list, so [`map_past`]'s test already sent it to `f`.
        leaf => f(leaf),
    }
}

/// The `piecewise` call `node` resolved with its values as they are (see [`resolve_piecewise`]).
pub(crate) fn select(node: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    resolve_piecewise(node, settings, &|value| Ok(value.clone()))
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

/// The `piecewise` call `node` with the unreachable cases of a `piecewise` call in its default
/// value dropped: the default is selected only when every condition of the call is false, so a
/// case of the nested call whose condition repeats one of the call's own conditions can never
/// be selected. The nested call dissolves into its own default value when no case of it is
/// left. A call with no default value, a default that is no `piecewise` call, and a default
/// whose cases repeat no condition are returned unchanged.
pub(crate) fn collapse_repeated_default(node: Expr) -> Expr {
    let Expr::Node(head, args) = &node else {
        return node;
    };
    let (pairs, otherwise) = args.as_chunks::<2>();
    let [default] = otherwise else {
        return node;
    };
    let Expr::Node(inner_head, inner_args) = default else {
        return node;
    };
    if !is_piecewise_head(inner_head) {
        return node;
    }
    let (inner_pairs, inner_otherwise) = inner_args.as_chunks::<2>();
    // Compared as presented: a condition the engine has just built orders its terms its own way.
    let presented = |condition: &Expr| crate::present::present(condition.clone());
    let own: Vec<Expr> = pairs.iter().map(|[_, own]| presented(own)).collect();
    let repeated = |condition: &Expr| own.contains(&presented(condition));
    if !inner_pairs.iter().any(|[_, condition]| repeated(condition)) {
        return node;
    }
    let mut kept = Vec::with_capacity(inner_args.len());
    for [value, condition] in inner_pairs {
        if !repeated(condition) {
            kept.push(value.clone());
            kept.push(condition.clone());
        }
    }
    let default = if kept.is_empty() {
        // No case of the nested call is left: it is its default value alone. Without a
        // default value of its own there is nothing to collapse to.
        let [only] = inner_otherwise else {
            return node;
        };
        only.clone()
    } else {
        kept.extend(inner_otherwise.iter().cloned());
        Expr::Node(inner_head.clone(), kept)
    };
    // The default is the last argument; the pairs before it stay as they are.
    let mut rebuilt = args[..args.len() - 1].to_vec();
    rebuilt.push(default);
    Expr::Node(head.clone(), rebuilt)
}
