//! The answer of a linear relation system in several unknowns: one `[x = a, y = b]` entry per
//! corner point of the region, ascending lexicographically, with a note that says what the
//! region is — bounded or not, the corners a strict inequality leaves out, and the typed
//! inequalities the others imply. The constraints come from [`super::linear`]; the region is
//! the closed polytope of their half-spaces, with strictness tested by a separate linear
//! program, since the polytope itself is closed.

use acas_engine::{EngineError, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::build::{eq, sym, vector};
use acas_expr::{Expr, Head, print_canonical};
use acas_i18n::Text;
use symplex::Bounds;
use symplex::context::Context;
use symplex::linprog::{LpProblem, LpSolution, LpStatus, Q, qi};
use symplex::polytope::Polytope;

use crate::context::{from_ex, math, new_context};
use crate::present::present;

use super::linear::{Constraint, Source, constraints_of};
use super::solve::{no_solutions, or_one_unknown_refusal};

/// More candidate corners than this — binomial(half-spaces, unknowns) — are too many to
/// enumerate.
pub(crate) const MAX_CANDIDATE_CORNERS: u64 = 20_000;

/// The note's first part for a bounded region.
const BOUNDED_NOTE: &str = "corner points of the region, bounded";
/// The note's first part for an unbounded region.
const UNBOUNDED_NOTE: &str = "corner points of the region, unbounded";

/// Solves the relation system of `items` in the `unknowns` (two or more) with the corner
/// points of its region. `asked` is the system as typed: echoed when the region has no corner
/// point, and read for the texts of the superfluous items. An `and` among the items reads as
/// its items and an `or` is refused (see [`or_one_unknown_refusal`]).
pub(crate) fn solve_region(
    asked: &Expr,
    items: &[Expr],
    unknowns: &[&str],
    settings: &EvalSettings,
) -> EngineResponse {
    let constraints = constraints_of(items, unknowns, settings, or_one_unknown_refusal)?;
    // The corner enumeration tries every choice of n half-spaces; refuse before running it
    // when there are too many candidates.
    if binomial_exceeds(constraints.len(), unknowns.len(), MAX_CANDIDATE_CORNERS) {
        return Err(too_many_corners());
    }
    // The items as typed, when `asked` is the same system, for the superfluous texts.
    let typed: Option<&[Expr]> = match asked {
        Expr::Node(Head::Vector, typed_items) if typed_items.len() == items.len() => {
            Some(typed_items)
        }
        _ => None,
    };
    if constraints.is_empty() {
        return Ok(no_corner_answer(asked));
    }
    let polytope =
        Polytope::new(constraints.iter().map(|c| c.halfspace.clone()).collect()).map_err(math)?;
    // The closed region first: empty, or left empty by the strict inequalities, is no solution.
    if polytope.is_empty().map_err(math)? {
        return no_solutions();
    }
    if constraints.iter().any(|c| c.strict) && !strict_feasible(&constraints, unknowns.len())? {
        return no_solutions();
    }
    let mut corners = polytope.vertices().map_err(math)?;
    if corners.is_empty() {
        return Ok(no_corner_answer(asked));
    }
    corners.sort();
    let ctx = new_context();
    let entries = corners
        .iter()
        .map(|corner| corner_entry(&ctx, unknowns, corner))
        .collect::<Result<Vec<_>, EngineError>>()?;
    // The note: bounded or not, then the corners a strict inequality leaves out, then the
    // typed inequalities the others imply.
    let mut note = vec![if polytope.is_bounded().map_err(math)? {
        Text::new("msg-engine-region-bounded", BOUNDED_NOTE)
    } else {
        Text::new("msg-engine-region-unbounded", UNBOUNDED_NOTE)
    }];
    let outside: Vec<String> = corners
        .iter()
        .zip(&entries)
        .filter(|(corner, _)| {
            constraints
                .iter()
                .any(|c| c.strict && c.halfspace.is_tight(corner))
        })
        .map(|(_, entry)| print_canonical(entry))
        .collect();
    if !outside.is_empty() {
        let points = outside.join(", ");
        note.push(text!(
            "msg-engine-region-outside",
            "not in the region: {points}",
            points
        ));
    }
    let superfluous = superfluous_items(&constraints, unknowns.len(), items, typed)?;
    if !superfluous.is_empty() {
        let items = superfluous.join(", ");
        note.push(text!(
            "msg-engine-region-superfluous",
            "superfluous: {items}",
            items
        ));
    }
    Ok(EngineOutput {
        results: entries,
        note: Text::join(note, "; "),
        warning: None,
    })
}

/// The echo of a region without a corner point — a strip, a half-plane, the whole space: the
/// system as typed, with the note.
fn no_corner_answer(asked: &Expr) -> EngineOutput {
    EngineOutput {
        results: vec![asked.clone()],
        note: Some(text!(
            "msg-engine-no-corner",
            "the region has no corner point"
        )),
        warning: None,
    }
}

/// One corner point as a result entry: the vector `[x = a, y = b, …]` in the unknowns' order.
pub(crate) fn corner_entry(
    ctx: &Context,
    unknowns: &[&str],
    corner: &[Q],
) -> Result<Expr, EngineError> {
    let entries = unknowns
        .iter()
        .zip(corner)
        .map(|(name, value)| {
            Ok(eq(
                sym(name),
                present(from_ex(&ctx.from_rational(value.clone()))?),
            ))
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(vector(entries))
}

/// The linear program that maximizes `t` under `t <= 1` and each strict constraint
/// `coeffs·x + constant >= t`, over the closed half-spaces — optimal `t > 0` exactly when some
/// point satisfies every strict constraint strictly. The unknowns are free variables (the
/// solver defaults them to `>= 0`); `t` is the last variable, bounded in [0, 1]. A caller with
/// extra rows — the optimiser's optimal face — adds them to the returned program before
/// solving.
pub(crate) fn strictness_program(constraints: &[Constraint], n: usize) -> LpProblem {
    // Variables: the n unknowns, then t in [0, 1]; maximize t.
    let mut objective = vec![qi(0); n + 1];
    objective[n] = qi(1);
    let mut lp = LpProblem::maximize(objective);
    for i in 0..n {
        lp = lp.free(i);
    }
    lp = lp.bounds(n, Bounds::closed(qi(0), qi(1)));
    for constraint in constraints {
        let halfspace = &constraint.halfspace;
        // Every row holds the n unknowns and t.
        let mut row = halfspace.coeffs.clone();
        row.push(if constraint.strict { -qi(1) } else { qi(0) });
        // coeffs·x - t >= -constant for a strict constraint, that is,
        // coeffs·x + constant >= t; coeffs·x >= -constant otherwise.
        lp = lp.ge(row, -&halfspace.constant);
    }
    lp
}

/// The verdict of a solved [`strictness_program`]: optimal `t > 0` means the strict
/// constraints hold somewhere, infeasible — no point fits even `t = 0` — means they hold
/// nowhere. `t` is bounded in [0, 1] and no budget is set, so unbounded and budget-exhausted
/// cannot happen; `internal` is the error text naming the program in that impossible case.
pub(crate) fn strictness_verdict(
    solution: LpSolution,
    internal: &str,
) -> Result<bool, EngineError> {
    match solution.status {
        LpStatus::Optimal => Ok(solution.objective.is_some_and(|t| t > qi(0))),
        LpStatus::Infeasible => Ok(false),
        LpStatus::Unbounded | LpStatus::BudgetExhausted => {
            Err(EngineError::Internal(internal.into()))
        }
    }
}

/// Whether some point of the closed region satisfies every strict constraint strictly: the
/// [`strictness_program`] solved as it stands — optimal `t > 0` exactly when the region is
/// non-empty under the strict inequalities.
pub(crate) fn strict_feasible(constraints: &[Constraint], n: usize) -> Result<bool, EngineError> {
    let solution = strictness_program(constraints, n).solve().map_err(math)?;
    strictness_verdict(
        solution,
        "solve: the strictness program is bounded and unbudgeted",
    )
}

/// The typed texts of the inequality items the other constraints imply, in the typed order:
/// an item is superfluous when no point of the other constraints violates it, so one that
/// only touches a corner counts, and a strict one that excludes a boundary point does not.
/// Items are dropped one at a time, the last typed first, so of two equal inequalities one is
/// kept. Only the inequality items are reported, never a declared-range constraint.
fn superfluous_items(
    constraints: &[Constraint],
    n: usize,
    items: &[Expr],
    typed: Option<&[Expr]>,
) -> Result<Vec<String>, EngineError> {
    let mut remaining: Vec<&Constraint> = constraints.iter().collect();
    let mut texts = Vec::new();
    for (index, item) in items.iter().enumerate().rev() {
        if !matches!(item, Expr::Node(head, _) if matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge))
        {
            continue;
        }
        let (own, others): (Vec<&Constraint>, Vec<&Constraint>) = remaining
            .iter()
            .copied()
            .partition(|c| c.source == Source::Item(index));
        if own.is_empty() || !implied(&own, &others, n)? {
            continue;
        }
        remaining = others;
        let asked = typed.map_or(item, |typed| &typed[index]);
        texts.push(print_canonical(asked));
    }
    texts.reverse();
    Ok(texts)
}

/// Whether every constraint of `own` holds wherever all of `others` do: the others together
/// with the negation of each one — strict for a closed constraint, closed for a strict one —
/// have no point.
fn implied(own: &[&Constraint], others: &[&Constraint], n: usize) -> Result<bool, EngineError> {
    for constraint in own {
        let mut negated: Vec<Constraint> = others.iter().map(|c| (*c).clone()).collect();
        negated.push(Constraint {
            halfspace: constraint.halfspace.flipped(),
            strict: !constraint.strict,
            source: constraint.source,
        });
        if strict_feasible(&negated, n)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether the binomial coefficient `C(m, n)` — the candidate corners of `m` half-spaces in
/// `n` unknowns — exceeds `cap`, computed with an early exit so no large number is built.
pub(crate) fn binomial_exceeds(m: usize, n: usize, cap: u64) -> bool {
    // C(m, n) = C(m, m - n): walk the smaller side, C(m, i + 1) = C(m, i) * (m - i) / (i + 1).
    let k = n.min(m.saturating_sub(n));
    let mut chosen: u128 = 1;
    for i in 0..k {
        chosen = chosen * (m - i) as u128 / (i + 1) as u128;
        if chosen > cap as u128 {
            return true;
        }
    }
    chosen > cap as u128
}

/// The refusal of a system with too many candidate corner points to try.
pub(crate) fn too_many_corners() -> EngineError {
    let max = MAX_CANDIDATE_CORNERS;
    EngineError::TooLarge(text!(
        "msg-engine-corners",
        "more than {max} candidate corner points",
        max
    ))
}
