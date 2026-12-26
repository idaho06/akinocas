//! Solve of a system of relations in one unknown: a list holding an inequality or a chain,
//! or a lone chain. The answer is the set where every relation holds — the intersection of
//! each relation's solution set, cut by the declared range of the unknown, over the reals —
//! one result entry per piece, printed as for a lone inequality (see
//! [`super::inequality::piece_entry`]). A relation symplex leaves unevaluated echoes the
//! input as typed; `≠` is refused; several unknowns keep the refusal of a system with an
//! inequality.

use std::collections::BTreeSet;

use acas_engine::{EngineError, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::{ChainKind, Expr, Head, Name};
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use crate::context::{free_names, single_var, to_ex};

use super::declared::Declared;
use super::inequality::{SetPieces, cut_pieces, echo, piece_entry, relation_context, relation_set};
use super::solve::no_solutions;

/// Solves a lone chain `a < x < b` (any of the four kinds) as the conjunction of its two
/// relations — `x > a` (or `x >= a`) and `x < b` (or `x <= b`) — intersected like the items
/// of a list (see [`solve_relations`]).
pub(crate) fn solve_chain(
    expr: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    let Expr::Node(Head::Chain(kind), children) = expr else {
        return Err(EngineError::Internal(
            "solve: a chain is a Chain node".into(),
        ));
    };
    let [a, mid, b] = children.as_slice() else {
        return Err(EngineError::Internal(
            "solve: a chain has three parts".into(),
        ));
    };
    let items = vec![
        Expr::Node(chain_lower_head(*kind), vec![mid.clone(), a.clone()]),
        Expr::Node(chain_upper_head(*kind), vec![mid.clone(), b.clone()]),
    ];
    solve_relations(&items, asked, vars, settings)
}

/// Solves a list of relations in one unknown — a vector whose items include an inequality or
/// a chain — as the intersection of each item's solution set (see [`solve_relations`]).
pub(crate) fn solve_system_relations(
    system: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    let Expr::Node(Head::Vector, items) = system else {
        return Err(EngineError::Internal(
            "solve: a system of relations is a vector".into(),
        ));
    };
    solve_relations(items, asked, vars, settings)
}

/// The lower relation of a chain `a ? x ? b` as an inequality head on `[x, a]`: `>` or `>=`
/// by whether the chain's lower end is closed.
fn chain_lower_head(kind: ChainKind) -> Head {
    if kind.lower_closed() {
        Head::Ge
    } else {
        Head::Gt
    }
}

/// The upper relation of a chain `a ? x ? b` as an inequality head on `[x, b]`: `<` or `<=`
/// by whether the chain's upper end is closed.
fn chain_upper_head(kind: ChainKind) -> Head {
    if kind.upper_closed() {
        Head::Le
    } else {
        Head::Lt
    }
}

/// The shared body of [`solve_chain`] and [`solve_system_relations`]: the solution sets of
/// the relations in `items` intersected, cut by the declared range of the unknown, one result
/// entry per piece. A relation symplex leaves unevaluated echoes `asked` as the single
/// result, with no note or warning.
fn solve_relations(
    items: &[Expr],
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    // ≠ is refused wherever it appears among the items.
    for item in items {
        if matches!(item, Expr::Node(Head::Ne, _)) {
            return Err(EngineError::Unsupported(
                "solving ≠ is not available yet".into(),
            ));
        }
    }
    let unknown = system_unknown(items, asked, vars)?;
    let all = Expr::Node(Head::Vector, items.to_vec());
    let ctx = relation_context(&all, unknown, settings)?;
    let var = ctx.symbol(unknown);
    let declaration = Declared::of(settings, unknown);
    // Each relation's solution set; a chain contributes both of its relations' sets.
    let mut sets: Vec<SetEx> = Vec::new();
    for item in items {
        for set in relation_sets(item, &ctx, &var)? {
            if set.has_unevaluated() {
                return echo(asked);
            }
            sets.push(set);
        }
    }
    // The intersection of all the sets, cut by the declared range.
    let Some((first, rest)) = sets.split_first() else {
        return Err(EngineError::Internal(
            "solve: a relation system has no relation".into(),
        ));
    };
    let mut combined = first.clone();
    for set in rest {
        combined = combined.intersection(set);
    }
    let combined = combined.simplify();
    match cut_pieces(&combined, declaration.as_ref(), &ctx) {
        SetPieces::Pieces(pieces, warning) => {
            if pieces.is_empty() {
                return no_solutions();
            }
            let results = pieces
                .iter()
                .map(|piece| piece_entry(unknown, piece, &ctx))
                .collect::<Result<Vec<_>, EngineError>>()?;
            Ok(EngineOutput {
                results,
                note: None,
                warning,
            })
        }
        SetPieces::Unevaluated(_) => echo(asked),
    }
}

/// The unknown of a relation system: the one variable of `vars`, else the single free
/// variable of all items together with `asked`'s. Anything else — several names, or none —
/// is the existing refusal of a system with an inequality in several unknowns.
fn system_unknown<'a>(
    items: &'a [Expr],
    asked: &'a Expr,
    vars: &'a [Name],
) -> Result<&'a str, EngineError> {
    let choice = match vars {
        [name] => Some(name.as_str()),
        [] => {
            let mut free = BTreeSet::new();
            for item in items {
                free.extend(free_names(item));
            }
            free.extend(free_names(asked));
            single_var(&free)
        }
        _ => None,
    };
    choice.ok_or_else(|| {
        EngineError::Unsupported("solving a system with an inequality is not available yet".into())
    })
}

/// The solution sets of one item of a relation system: an inequality gives one set, a chain
/// both of its relations' sets, an equation its roots as a finite set, any other expression
/// the set of its roots as `e = 0`. A set symplex leaves unevaluated has `has_unevaluated`
/// set, and the caller echoes.
fn relation_sets(item: &Expr, ctx: &Context, var: &Ex) -> Result<Vec<SetEx>, EngineError> {
    match item {
        Expr::Node(head, children) if matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge) => {
            let [l, r] = children.as_slice() else {
                return Err(EngineError::Internal(
                    "solve: an inequality has two sides".into(),
                ));
            };
            let f = to_ex(ctx, l)? - to_ex(ctx, r)?;
            Ok(vec![relation_set(&f, var, head)?])
        }
        Expr::Node(Head::Chain(kind), children) => {
            let [a, mid, b] = children.as_slice() else {
                return Err(EngineError::Internal(
                    "solve: a chain has three parts".into(),
                ));
            };
            let lower = to_ex(ctx, mid)? - to_ex(ctx, a)?;
            let upper = to_ex(ctx, mid)? - to_ex(ctx, b)?;
            Ok(vec![
                relation_set(&lower, var, &chain_lower_head(*kind))?,
                relation_set(&upper, var, &chain_upper_head(*kind))?,
            ])
        }
        Expr::Node(Head::Eq, children) => {
            let [l, r] = children.as_slice() else {
                return Err(EngineError::Internal(
                    "solve: an equation has two sides".into(),
                ));
            };
            let f = to_ex(ctx, l)? - to_ex(ctx, r)?;
            Ok(vec![f.solve_as_set(var)])
        }
        // A bare expression is an equation `e = 0`, as [`super::solve::equation`] reads it.
        other => {
            let f = to_ex(ctx, other)?;
            Ok(vec![f.solve_as_set(var)])
        }
    }
}
