//! The answer of a linear relation system in several unknowns: one `[x = a, y = b]` entry per
//! corner point of the region, ascending lexicographically, with a note that says what the
//! region is — bounded or not, the corners a strict inequality leaves out, and the typed
//! inequalities the others imply. The constraints come from [`super::linear`]; the region is
//! the closed polytope of their half-spaces, with strictness tested by a separate linear
//! program, since the polytope itself is closed.

use acas_engine::{EngineError, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::build::{eq, sym, vector};
use acas_expr::{Expr, Head, print_canonical};
use symplex::Bounds;
use symplex::context::Context;
use symplex::linprog::{LpProblem, LpStatus, Q, qi};
use symplex::polytope::Polytope;

use crate::context::{from_ex, math, new_context};
use crate::present::present;

use super::linear::{Constraint, Source, constraints_of};
use super::solve::no_solutions;

/// More candidate corners than this — binomial(half-spaces, unknowns) — are too many to
/// enumerate.
pub(crate) const MAX_CANDIDATE_CORNERS: u64 = 20_000;

/// The note's first part for a bounded region.
const BOUNDED_NOTE: &str = "corner points of the region, bounded";
/// The note's first part for an unbounded region.
const UNBOUNDED_NOTE: &str = "corner points of the region, unbounded";

/// Solves the relation system of `items` in the `unknowns` (two or more) with the corner
/// points of its region. `asked` is the system as typed: echoed when the region has no corner
/// point, and read for the texts of the superfluous items.
pub(crate) fn solve_region(
    asked: &Expr,
    items: &[Expr],
    unknowns: &[&str],
    settings: &EvalSettings,
) -> EngineResponse {
    let constraints = constraints_of(items, unknowns, settings)?;
    // The corner enumeration tries every choice of n half-spaces; refuse before running it
    // when there are too many candidates.
    if binomial_exceeds(constraints.len(), unknowns.len(), MAX_CANDIDATE_CORNERS) {
        return Err(EngineError::TooLarge(format!(
            "more than {MAX_CANDIDATE_CORNERS} candidate corner points"
        )));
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
    let mut note = if polytope.is_bounded().map_err(math)? {
        BOUNDED_NOTE.to_string()
    } else {
        UNBOUNDED_NOTE.to_string()
    };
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
        note.push_str(&format!("; not in the region: {}", outside.join(", ")));
    }
    let superfluous = superfluous_items(&polytope, &constraints, items, typed)?;
    if !superfluous.is_empty() {
        note.push_str(&format!("; superfluous: {}", superfluous.join(", ")));
    }
    Ok(EngineOutput {
        results: entries,
        note: Some(note),
        warning: None,
    })
}

/// The echo of a region without a corner point — a strip, a half-plane, the whole space: the
/// system as typed, with the note.
fn no_corner_answer(asked: &Expr) -> EngineOutput {
    EngineOutput {
        results: vec![asked.clone()],
        note: Some("the region has no corner point".into()),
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
                present(from_ex(&ctx.from_ratio(value.clone()))?),
            ))
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(vector(entries))
}

/// Whether some point of the closed region satisfies every strict constraint strictly: the
/// linear program that maximizes `t` under `t <= 1` and each strict constraint
/// `coeffs·x + constant >= t`, over the closed half-spaces — optimal `t > 0` exactly when the
/// region is non-empty. The unknowns are free variables (the solver defaults them to `>= 0`).
pub(crate) fn strict_feasible(constraints: &[Constraint], n: usize) -> Result<bool, EngineError> {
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
    let solution = lp.solve().map_err(math)?;
    match solution.status {
        LpStatus::Optimal => Ok(solution.objective.is_some_and(|t| t > qi(0))),
        LpStatus::Infeasible => Ok(false),
        // `t` is bounded in [0, 1] and no budget is set, so neither can happen.
        LpStatus::Unbounded | LpStatus::BudgetExhausted => Err(EngineError::Internal(
            "solve: the strictness program is bounded and unbudgeted".into(),
        )),
    }
}

/// The typed texts of the inequality items the other constraints imply: an item is superfluous
/// when none of its half-spaces is tight at any corner — [`Polytope::irredundant`] keeps
/// exactly the half-spaces tight at a vertex — judged on the closed half-spaces. Only the
/// inequality items are reported, never a declared-range constraint.
fn superfluous_items(
    polytope: &Polytope,
    constraints: &[Constraint],
    items: &[Expr],
    typed: Option<&[Expr]>,
) -> Result<Vec<String>, EngineError> {
    let kept = polytope.irredundant().map_err(math)?;
    let mut texts = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if !matches!(item, Expr::Node(head, _) if matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge))
        {
            continue;
        }
        let mut any = false;
        let mut all_redundant = true;
        for constraint in constraints
            .iter()
            .filter(|c| c.source == Source::Item(index))
        {
            any = true;
            if kept.halfspaces().contains(&constraint.halfspace) {
                all_redundant = false;
                break;
            }
        }
        if any && all_redundant {
            let text = match typed {
                Some(typed) => print_canonical(&typed[index]),
                None => print_canonical(item),
            };
            texts.push(text);
        }
    }
    Ok(texts)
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
