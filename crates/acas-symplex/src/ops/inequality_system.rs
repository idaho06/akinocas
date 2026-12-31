//! Solve of a system of relations: a list of relations, a lone chain, or a condition joined by
//! `and`/`or`. In one unknown the answer is the set where the condition holds over the reals —
//! [`condition_set`] builds it: a list and an `and` intersect the items' sets, an `or` unites
//! them, a chain intersects its two relations' sets, and each relation's set is cut by the
//! domain conditions of that relation alone — then the whole set is cut once by the declared
//! range of the unknown — one result entry per piece, printed as for a lone inequality (see
//! [`super::inequality::piece_entry`]). In several unknowns the answer is the corner points of
//! the region (see [`super::region`]), over the exact linear constraints of [`super::linear`],
//! where an `and` reads as a list and an `or` is refused. A condition symplex leaves
//! unevaluated echoes the input as typed; `≠` in one unknown solves as two inequalities, in
//! several unknowns it is refused.

use std::collections::BTreeSet;

use acas_engine::{EngineError, EngineResponse, EvalSettings};
use acas_expr::{Expr, Head, Name};
use acas_i18n::Text;
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use crate::context::{free_names, to_ex};

use super::conditions::{cut_by_domain, domain_sets, intersect_all, with_parameter_conditions};
use super::declared::Declared;
use super::inequality::{
    SetPieces, cut_pieces, order_difference, pieces_answer, relation_context, relation_set,
};
use super::simplify::joined_options;
use super::solve::{echo, system_inequality_refusal};

/// Solves a lone chain `a < x < b` (any of the four kinds) as a relation system of one item,
/// the chain itself — its two relations, `x > a` (or `x >= a`) and `x < b` (or `x <= b`),
/// intersected like the items of a list (see [`solve_relations`], [`condition_set`]).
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

/// The body of a relation system, shared by [`solve_chain`] and the relation paths of
/// [`super::solve`]: `whole` is the system as evaluated — a vector of relations, a lone chain,
/// or a condition joined by `and`/`or`. In one unknown the solution set of the whole condition
/// (see [`condition_set`]), cut by the declared range of the unknown, gives one result entry
/// per piece; in several unknowns the corner points of the region (see [`super::region`]),
/// where an `and` reads as a list of items and an `or` is refused (see
/// [`super::solve::or_one_unknown_refusal`]). A condition symplex leaves unevaluated echoes
/// `asked` as the single result (see [`echo`]).
pub(crate) fn solve_relations(
    whole: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
    holds_where: &mut Vec<Expr>,
) -> EngineResponse {
    let items: &[Expr] = match whole {
        Expr::Node(Head::Vector, items) => items.as_slice(),
        Expr::Node(Head::Chain(_) | Head::And | Head::Or, _) => std::slice::from_ref(whole),
        _ => {
            return Err(EngineError::Internal(
                "solve: a relation system is a vector, a chain or a joined condition".into(),
            ));
        }
    };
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
    let pieces = system_pieces(whole, asked, unknown, settings);
    with_parameter_conditions(pieces, whole, &[unknown], settings, holds_where)
}

/// The pieces of a relation system in one unknown: the solution set of the whole condition
/// (see [`condition_set`]), simplified and cut once by the declared range of the unknown. A
/// set with an unevaluated part or no interval form echoes the input as typed; the domain
/// warnings of the parts join the answer's warning.
fn system_pieces(
    whole: &Expr,
    asked: &Expr,
    unknown: &str,
    settings: &EvalSettings,
) -> EngineResponse {
    let ctx = relation_context(whole, unknown, settings)?;
    let var = ctx.symbol(unknown);
    let declaration = Declared::of(settings, unknown);
    let (set, domain_warning) = condition_set(whole, &ctx, &var, unknown)?;
    match cut_pieces(&set.simplify(), declaration.as_ref(), &ctx) {
        SetPieces::Pieces(pieces, warning) => {
            let warning = joined_options([warning, domain_warning]);
            pieces_answer(unknown, &pieces, warning, &ctx)
        }
        SetPieces::Unevaluated(_) => echo(asked),
    }
}

/// The solution set of a condition in one unknown over the reals, with the domain warning its
/// parts carry. A list and an `and` intersect the items' sets; an `or` unites them; a chain
/// intersects its two relations' sets; a relation or a bare expression gives the set
/// [`relation_sets`] builds, cut by the domain conditions of that relation alone
/// ([`domain_sets`], then [`cut_by_domain`]) — in `sqrt(x) > 2 or x < -3` the domain of the
/// root cuts only its own relation's set, so `x < -3` survives. `u /= v` is `u - v < 0` united
/// with `u - v > 0`, cut by its own domain conditions too. The set a combination builds is
/// structural until simplified: the caller simplifies it before asking for its intervals, and
/// a set with an unevaluated part or no interval form has no pieces.
pub(crate) fn condition_set(
    expr: &Expr,
    ctx: &Context,
    var: &Ex,
    unknown: &str,
) -> Result<(SetEx, Option<Text>), EngineError> {
    match expr {
        // A list and an `and` hold as every item does, an `or` as any item does: the items'
        // sets intersected in the first case, united in the second.
        Expr::Node(head @ (Head::Vector | Head::And | Head::Or), items) => {
            let (sets, warning) = parts_sets(items, ctx, var, unknown)?;
            let Some((first, rest)) = sets.split_first() else {
                return Err(EngineError::Internal(
                    "solve: a joined condition has at least one item".into(),
                ));
            };
            let combined = if *head == Head::Or {
                rest.iter().fold(first.clone(), |acc, set| acc.union(set))
            } else {
                intersect_all(first.clone(), rest)
            };
            Ok((combined, warning))
        }
        // `u /= v` holds where `u - v` is below or above zero.
        Expr::Node(Head::Ne, children) => {
            let [u, v] = children.as_slice() else {
                return Err(EngineError::Internal(
                    "solve: a ≠ relation has two sides".into(),
                ));
            };
            let f = to_ex(ctx, u)? - to_ex(ctx, v)?;
            let set = f.solve_lt(var).union(&f.solve_gt(var));
            let (cuts, warning) = domain_sets(expr, ctx, var, unknown)?;
            Ok(cut_by_domain(set, &cuts, warning))
        }
        // A relation, a chain or a bare expression: the sets [`relation_sets`] builds — a
        // chain both of its relations' — intersected and cut by the domain conditions of the
        // relation alone, so one part's domain never cuts another part's set.
        _ => {
            let sets = relation_sets(expr, ctx, var)?;
            let Some((first, rest)) = sets.split_first() else {
                return Err(EngineError::Internal(
                    "solve: a relation gives at least one set".into(),
                ));
            };
            let combined = intersect_all(first.clone(), rest);
            let (cuts, warning) = domain_sets(expr, ctx, var, unknown)?;
            Ok(cut_by_domain(combined, &cuts, warning))
        }
    }
}

/// The solution sets of the items of a list or a joined condition, with their joined domain
/// warning (see [`condition_set`]).
fn parts_sets(
    items: &[Expr],
    ctx: &Context,
    var: &Ex,
    unknown: &str,
) -> Result<(Vec<SetEx>, Option<Text>), EngineError> {
    let mut sets = Vec::with_capacity(items.len());
    let mut warnings = Vec::with_capacity(items.len());
    for item in items {
        let (set, warning) = condition_set(item, ctx, var, unknown)?;
        sets.push(set);
        warnings.push(warning);
    }
    Ok((sets, joined_options(warnings)))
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
    choice.ok_or_else(system_inequality_refusal)
}

/// The solution sets of one part of a condition: an inequality gives one set, a chain both of
/// its relations' sets, an equation its roots as a finite set, any other expression the set of
/// its roots as `e = 0`. A set symplex leaves unevaluated keeps `has_unevaluated` set, so the
/// set the parts combine into has no pieces and the caller echoes.
fn relation_sets(item: &Expr, ctx: &Context, var: &Ex) -> Result<Vec<SetEx>, EngineError> {
    match item {
        Expr::Node(head, children) if matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge) => {
            let [l, r] = children.as_slice() else {
                return Err(EngineError::Internal(
                    "solve: an inequality has two sides".into(),
                ));
            };
            let Some(f) = order_difference(ctx, l, r)? else {
                return Ok(vec![ctx.empty_set()]);
            };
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
            // The lower relation reads `mid > a`, so the middle part comes first in both.
            let lower = order_difference(ctx, mid, a)?;
            let upper = order_difference(ctx, mid, b)?;
            let (Some(lower), Some(upper)) = (lower, upper) else {
                return Ok(vec![ctx.empty_set()]);
            };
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
