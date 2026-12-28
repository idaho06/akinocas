//! Solve of a system of relations: a list holding an inequality or a chain, or a lone chain.
//! In one unknown the answer is the set where every relation holds — the intersection of each
//! relation's solution set, cut by the domain conditions of every item and by the declared
//! range of the unknown, over the reals — one result entry per piece, printed as for a lone
//! inequality (see [`super::inequality::piece_entry`]). In several unknowns the answer is the
//! corner points of the region (see [`super::region`]), over the exact linear constraints of
//! [`super::linear`]. A relation symplex leaves unevaluated echoes the input as typed; `≠` is
//! refused.

use std::collections::BTreeSet;

use acas_engine::{EngineError, EngineResponse, EvalSettings};
use acas_expr::{Expr, Head, Name};
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use crate::context::{free_names, to_ex};

use super::conditions::{cut_by_domain, domain_sets, intersect_all, with_parameter_conditions};
use super::declared::Declared;
use super::inequality::{SetPieces, cut_pieces, pieces_answer, relation_context, relation_set};
use super::simplify::joined_options;
use super::solve::echo;
use super::solve::{NE_REFUSAL, SYSTEM_INEQUALITY_REFUSAL};

/// Solves a lone chain `a < x < b` (any of the four kinds) as a relation system of one item,
/// the chain itself — its two relations, `x > a` (or `x >= a`) and `x < b` (or `x <= b`),
/// intersected like the items of a list (see [`solve_relations`], [`relation_sets`]).
pub(crate) fn solve_chain(
    expr: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
    holds_where: &mut Vec<Expr>,
) -> EngineResponse {
    let Expr::Node(Head::Chain(_), children) = expr else {
        return Err(EngineError::Internal(
            "solve: a chain is a Chain node".into(),
        ));
    };
    if children.len() != 3 {
        return Err(EngineError::Internal(
            "solve: a chain has three parts".into(),
        ));
    }
    solve_relations(expr, asked, vars, settings, holds_where)
}

/// The body of a relation system, shared by [`solve_chain`] and the relation path of
/// [`super::solve`]: `whole` is the system as evaluated — a vector of relations, or a lone
/// chain, which counts as one item. In one unknown, the solution sets of the relations and the
/// domain condition sets of the items (see [`super::conditions::domain_sets`]), intersected
/// and cut by the declared range of the unknown, give one result entry per piece; in several
/// unknowns, the corner points of the region (see [`super::region`]). A relation symplex
/// leaves unevaluated echoes `asked` as the single result (see [`echo`]).
pub(crate) fn solve_relations(
    whole: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
    holds_where: &mut Vec<Expr>,
) -> EngineResponse {
    let items: &[Expr] = match whole {
        Expr::Node(Head::Vector, items) => items.as_slice(),
        Expr::Node(Head::Chain(_), _) => std::slice::from_ref(whole),
        _ => {
            return Err(EngineError::Internal(
                "solve: a relation system is a vector or a chain".into(),
            ));
        }
    };
    // ≠ is refused wherever it appears among the items.
    if items
        .iter()
        .any(|item| matches!(item, Expr::Node(Head::Ne, _)))
    {
        return Err(EngineError::Unsupported(NE_REFUSAL.into()));
    }
    // The unknowns: the named vars in their order, else every free name alphabetically.
    let unknowns: Vec<&str> = if vars.is_empty() {
        let mut free = free_names(whole);
        free.extend(free_names(asked));
        free.into_iter().collect()
    } else {
        let mut seen = BTreeSet::new();
        vars.iter()
            .map(Name::as_str)
            .filter(|name| seen.insert(*name))
            .collect()
    };
    // Several unknowns: the corner points of the region (see [`super::region`]).
    if unknowns.len() > 1 {
        let corners = super::region::solve_region(asked, items, &unknowns, settings);
        return with_parameter_conditions(corners, whole, &unknowns, settings, holds_where);
    }
    let unknown = system_unknown(&unknowns, vars)?;
    let pieces = system_pieces(whole, asked, items, unknown, settings);
    with_parameter_conditions(pieces, whole, &[unknown], settings, holds_where)
}

/// The pieces of a relation system in one unknown: the relations' solution sets intersected.
fn system_pieces(
    whole: &Expr,
    asked: &Expr,
    items: &[Expr],
    unknown: &str,
    settings: &EvalSettings,
) -> EngineResponse {
    let ctx = relation_context(whole, unknown, settings)?;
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
    // The domain conditions of every item, from the typed expression before conversion.
    let (cuts, domain_warning) = domain_sets(whole, &ctx, &var, unknown)?;
    // The intersection of the relations' sets, cut by the domain, then by the declared range.
    let Some((first, rest)) = sets.split_first() else {
        return Err(EngineError::Internal(
            "solve: a relation system has no relation".into(),
        ));
    };
    let relations = intersect_all(first.clone(), rest);
    let (combined, domain_warning) = cut_by_domain(relations, &cuts, domain_warning);
    match cut_pieces(&combined, declaration.as_ref(), &ctx) {
        SetPieces::Pieces(pieces, warning) => {
            let warning = joined_options([warning, domain_warning]);
            pieces_answer(unknown, &pieces, warning, &ctx)
        }
        SetPieces::Unevaluated(_) => echo(asked),
    }
}

/// The unknown of a relation system in one unknown: the one variable of `vars`, else the single
/// entry of `unknowns` — the free names of the system together with `asked`'s, which
/// [`solve_relations`] collects either way. Anything else — several names, or none — is the
/// existing refusal of a system with an inequality; several unknowns never reach here,
/// [`solve_relations`] hands them to [`super::region`] first.
fn system_unknown<'a>(unknowns: &[&'a str], vars: &'a [Name]) -> Result<&'a str, EngineError> {
    let choice = match vars {
        [name] => Some(name.as_str()),
        [] => match unknowns {
            [only] => Some(*only),
            _ => None,
        },
        _ => None,
    };
    choice.ok_or_else(|| EngineError::Unsupported(SYSTEM_INEQUALITY_REFUSAL.into()))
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
            // The chain `a ? mid ? b` holds as both of its relations: `mid > a` (`>=` when
            // the lower end is closed) and `mid < b` (`<=` when the upper end is closed).
            let mid_ex = to_ex(ctx, mid)?;
            let lower = mid_ex.clone() - to_ex(ctx, a)?;
            let upper = mid_ex - to_ex(ctx, b)?;
            let lower_head = if kind.lower_closed() {
                Head::Ge
            } else {
                Head::Gt
            };
            let upper_head = if kind.upper_closed() {
                Head::Le
            } else {
                Head::Lt
            };
            Ok(vec![
                relation_set(&lower, var, &lower_head)?,
                relation_set(&upper, var, &upper_head)?,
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
