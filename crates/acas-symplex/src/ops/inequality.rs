//! Solve of an inequality in one unknown: symplex's sign-chart solution of `l - r` against 0,
//! one result entry per piece of the solution set, ascending.

use acas_engine::{EngineError, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::build::{node, sym};
use acas_expr::{ChainKind, Expr, Head, Name};
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::{Interval, IntervalKind};

use crate::context::{declare, declare_forced, from_ex, new_context, to_ex};
use crate::present;

use super::solve::{no_solutions, solution_entry, unknown_of};

/// Solves one inequality `l < r`, `l <= r`, `l > r` or `l >= r` for the unknown — the one
/// targeted variable (see [`unknown_of`]) — as `l - r` against 0 with the same direction, over
/// the reals: symplex's `solve_lt`/`solve_le`/`solve_gt`/`solve_ge` honour the unknown's declared
/// assumptions, so a positive or integer unknown keeps only its own part of the answer.
///
/// The unknown is solved over the real line whatever the domain setting: with no declaration
/// of its own in the request it is forced real, with one (positive, integer, …) it keeps it;
/// every other name keeps its request declaration (default per domain). Each interval piece of
/// the solution set gives one result entry (see [`piece_entry`]); the empty set gives an empty
/// result with the "No solutions found" note. A set symplex could not solve — a `ConditionSet`,
/// or an `ImageSet` for a periodic case — echoes the inequality as typed (see [`echo`]).
pub(crate) fn solve_inequality(
    expr: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    let Expr::Node(head, children) = expr else {
        return Err(EngineError::Internal(
            "solve: an inequality is a relation node".into(),
        ));
    };
    let [l, r] = children.as_slice() else {
        return Err(EngineError::Internal(
            "solve: an inequality has two sides".into(),
        ));
    };
    let unknown = unknown_of(expr, vars)?;
    let ctx = new_context();
    // The unknown is real whatever the domain setting says, unless the request declares it
    // itself; every other name keeps its request declaration (default per domain).
    if settings
        .assumptions
        .iter()
        .any(|a| a.var.as_str() == unknown)
    {
        declare(&ctx, expr, settings)?;
    } else {
        declare_forced(&ctx, expr, settings, unknown, &[Assumption::Real])?;
    }
    let f = to_ex(&ctx, l, settings)? - to_ex(&ctx, r, settings)?;
    let var = ctx.symbol(unknown);
    let set = match head {
        Head::Lt => f.solve_lt(&var),
        Head::Le => f.solve_le(&var),
        Head::Gt => f.solve_gt(&var),
        Head::Ge => f.solve_ge(&var),
        _ => {
            return Err(EngineError::Internal(
                "solve: not an inequality head".into(),
            ));
        }
    };
    // A set symplex leaves unevaluated, or that is not a union of intervals (a periodic
    // ImageSet), is echoed as typed.
    if set.has_unevaluated() {
        return echo(expr);
    }
    let Some(pieces) = set.as_intervals() else {
        return echo(expr);
    };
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
        warning: None,
    })
}

/// One result entry for one interval piece of the solution set: both ends infinite is every
/// value of the unknown (`x = @1`), only the lower end infinite a half line below (`x < u` or
/// `x <= u`), only the upper end infinite one above (`x > l` or `x >= l`), a point an equation
/// (`x = l`), anything else a chained relation (`l < x < u`, closed ends per the piece's kind).
fn piece_entry(unknown: &str, piece: &Interval<Ex>, ctx: &Context) -> Result<Expr, EngineError> {
    let x = sym(unknown);
    // A closed end of the piece belongs to the set: Closed at both ends, RightOpen at the
    // lower one, LeftOpen at the upper one.
    let lower_closed = matches!(piece.kind, IntervalKind::Closed | IntervalKind::RightOpen);
    let upper_closed = matches!(piece.kind, IntervalKind::Closed | IntervalKind::LeftOpen);
    let lo = end(&piece.lower)?;
    let hi = end(&piece.upper)?;
    if is_negative_infinity(&lo) {
        if is_infinity(&hi) {
            return solution_entry(unknown, &ctx.symbol("@1"));
        }
        return Ok(node(
            if upper_closed { Head::Le } else { Head::Lt },
            vec![x, hi],
        ));
    }
    if is_infinity(&hi) {
        return Ok(node(
            if lower_closed { Head::Ge } else { Head::Gt },
            vec![x, lo],
        ));
    }
    if piece.lower == piece.upper {
        return solution_entry(unknown, &piece.lower);
    }
    Ok(node(
        Head::Chain(ChainKind::new(lower_closed, upper_closed)),
        vec![lo, x, hi],
    ))
}

/// One interval end converted back and presented.
fn end(e: &Ex) -> Result<Expr, EngineError> {
    Ok(present(from_ex(e)?))
}

/// Whether the converted end is `inf`.
fn is_infinity(end: &Expr) -> bool {
    matches!(end, Expr::Sym(name) if name.as_str() == "inf")
}

/// Whether the converted end is `-inf`.
fn is_negative_infinity(end: &Expr) -> bool {
    matches!(end, Expr::Node(Head::Neg, children) if matches!(children.as_slice(), [Expr::Sym(name)] if name.as_str() == "inf"))
}

/// The inequality echoed as typed: one result, no rewriting, no note.
fn echo(expr: &Expr) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expr.clone()],
        note: None,
        warning: None,
    })
}
