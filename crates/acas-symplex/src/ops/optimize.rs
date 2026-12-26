//! `maximize(f, constraints)` and `minimize(f, constraints)`: a linear objective over linear
//! constraints, answered as one expression — the optimal corner points `[x = a, y = b]` in
//! ascending lexicographic order, then the value — with a note where the answer needs one.
//! The constraints are the exact half-spaces of [`super::linear`]. The closed linear program
//! gives the value and the verdict (no solution, unbounded, optimal); the optimal face — the
//! region cut by the objective equal to the value — gives the corner points and says whether
//! other points are optimal too; and a second linear program on that face decides whether a
//! strict constraint leaves the optimum unattained, since the polytope itself is closed.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{neg, sym, vector};
use acas_expr::{Expr, Head};
use symplex::Bounds;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::linprog::{LpProblem, LpSolution, LpStatus, Q, qi};
use symplex::polytope::{HalfSpace, Polytope};

use crate::context::{declare, free_names, from_ex, math, new_context, to_ex};
use crate::present::present;

use super::linear::{Constraint, constraints_of};
use super::region::{MAX_CANDIDATE_CORNERS, binomial_exceeds, corner_entry, strict_feasible};
use super::solve::NO_SOLUTIONS_NOTE;

/// The direction of an optimization call.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    /// `maximize(f, constraints)`: the largest value of the objective over the region.
    Maximize,
    /// `minimize(f, constraints)`: the smallest value of the objective over the region.
    Minimize,
}

impl Direction {
    /// The name of the call, for the refusal messages.
    fn name(self) -> &'static str {
        match self {
            Direction::Maximize => "maximize",
            Direction::Minimize => "minimize",
        }
    }
}

/// The value of a `maximize`/`minimize` call whose arguments the command walk already
/// evaluated: the answer as one expression, with the note the answer carries pushed to
/// `notes`. `None` — the call stays unchanged — when the call does not have exactly two
/// arguments.
pub(crate) fn eval(
    children: &[Expr],
    settings: &EvalSettings,
    direction: Direction,
    notes: &mut Vec<String>,
) -> Result<Option<Expr>, EngineError> {
    let [objective, constraints] = children else {
        return Ok(None);
    };
    // The operand passes first: a vector relation such as `A . [x, y] <= b` reads element by
    // element only once the dot product is its vector. The calculus warnings have no channel
    // here, as the solve call has none.
    let objective = super::evaluate_operands(objective, settings, Some(&mut Vec::new()))?;
    let constraints = super::evaluate_operands(constraints, settings, Some(&mut Vec::new()))?;
    // The constraints as items: a vector's entries, or the one relation or chain itself.
    let items: &[Expr] = match &constraints {
        Expr::Node(Head::Vector, items) => items.as_slice(),
        other => std::slice::from_ref(other),
    };
    // The unknowns: the free names of the objective and the constraints, alphabetically.
    let mut free = free_names(&objective);
    free.extend(free_names(&constraints));
    let unknowns: Vec<&str> = free.into_iter().collect();
    if unknowns.is_empty() {
        return Err(EngineError::Unsupported(format!(
            "{}: the objective and the constraints name no unknown",
            direction.name()
        )));
    }
    let (coeffs, constant) =
        objective_coeffs(&objective, &constraints, &unknowns, settings, direction)?;
    let constraints = constraints_of(items, &unknowns, settings)?;
    optimize(
        &coeffs,
        &constant,
        &constraints,
        &unknowns,
        direction,
        notes,
    )
    .map(Some)
}

/// The objective read as exact rational coefficients `coeffs·x + constant` in the unknowns.
/// Refused — with a message naming the call — when it is not affine in the unknowns or a
/// coefficient is not a rational number.
fn objective_coeffs(
    objective: &Expr,
    constraints: &Expr,
    unknowns: &[&str],
    settings: &EvalSettings,
    direction: Direction,
) -> Result<(Vec<Q>, Q), EngineError> {
    let ctx = new_context();
    declare(
        &ctx,
        &vector(vec![objective.clone(), constraints.clone()]),
        settings,
    )?;
    let vars: Vec<Ex> = unknowns.iter().map(|name| ctx.symbol(name)).collect();
    let ex = to_ex(&ctx, objective)?;
    // One half-space read of the objective: `coeffs·x + constant >= 0` is its affine shape.
    let polytope = Polytope::from_exprs(&[ex], &vars).map_err(|error| match error {
        SymplexError::InvalidArgument { .. } => EngineError::Unsupported(format!(
            "{}: the objective must be linear in the unknowns with rational coefficients",
            direction.name()
        )),
        other => math(other),
    })?;
    let Some(halfspace) = polytope.halfspaces().first() else {
        return Err(EngineError::Internal(
            "maximize: the objective read gives one half-space".into(),
        ));
    };
    Ok((halfspace.coeffs.clone(), halfspace.constant.clone()))
}

/// The linear program over the exact constraints, answered as one expression with its note
/// pushed to `notes`. Every unknown is a free variable (the solver defaults them to `>= 0`),
/// and strictness is read after the closed program, which gives the value.
fn optimize(
    coeffs: &[Q],
    constant: &Q,
    constraints: &[Constraint],
    unknowns: &[&str],
    direction: Direction,
    notes: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    let n = unknowns.len();
    // The closed program: each half-space as a `>=` row, strict flags read later.
    let mut lp = match direction {
        Direction::Maximize => LpProblem::maximize(coeffs.to_vec()),
        Direction::Minimize => LpProblem::minimize(coeffs.to_vec()),
    };
    for i in 0..n {
        lp = lp.free(i);
    }
    for constraint in constraints {
        lp = lp.ge(
            constraint.halfspace.coeffs.clone(),
            -&constraint.halfspace.constant,
        );
    }
    let LpSolution {
        status,
        x,
        objective,
        ..
    } = lp.solve().map_err(math)?;
    // The closed region empty, or left empty by the strict inequalities, is no solution.
    if status == LpStatus::Infeasible
        || constraints.iter().any(|c| c.strict) && !strict_feasible(constraints, n)?
    {
        notes.push(NO_SOLUTIONS_NOTE.into());
        return Ok(vector(Vec::new()));
    }
    if status == LpStatus::Unbounded {
        let (result, note) = match direction {
            Direction::Maximize => (sym("inf"), "the objective has no maximum over the region"),
            Direction::Minimize => (
                neg(sym("inf")),
                "the objective has no minimum over the region",
            ),
        };
        notes.push(note.into());
        return Ok(result);
    }
    if status == LpStatus::BudgetExhausted {
        // No budget is set, so this cannot happen.
        return Err(EngineError::Internal(
            "maximize: the linear program runs without a budget".into(),
        ));
    }
    let Some(objective_value) = objective else {
        return Err(EngineError::Internal(
            "maximize: an optimal program has its value".into(),
        ));
    };
    // The value counts the objective's constant term.
    let value = objective_value + constant;
    // The optimal face: the region cut by the objective equal to the value, as two
    // half-spaces. Its corners are the optimal corner points.
    if binomial_exceeds(constraints.len() + 2, n, MAX_CANDIDATE_CORNERS) {
        return Err(EngineError::TooLarge(format!(
            "more than {MAX_CANDIDATE_CORNERS} candidate corner points"
        )));
    }
    let mut halfspaces: Vec<HalfSpace> = constraints
        .iter()
        .map(|constraint| constraint.halfspace.clone())
        .collect();
    halfspaces.push(HalfSpace {
        coeffs: coeffs.to_vec(),
        constant: constant - &value,
    });
    halfspaces.push(HalfSpace {
        coeffs: coeffs.iter().map(|c| -c).collect(),
        constant: &value - constant,
    });
    let face = Polytope::new(halfspaces).map_err(math)?;
    let mut corners = face.vertices().map_err(math)?;
    corners.sort();
    let bounded = face.is_bounded().map_err(math)?;
    // The note: a face of several corners has every point between them optimal, an unbounded
    // face has other optimal points besides its corners, and a single point is the unique
    // optimum.
    let mut note = match (bounded, corners.len()) {
        (true, 0 | 1) => None,
        (true, _) => Some("every point between them is optimal".to_string()),
        (false, _) => {
            Some("the optimal face is unbounded; other points are optimal too".to_string())
        }
    };
    // Strictness: the value is attained exactly when some point of the face satisfies every
    // strict constraint strictly.
    if constraints.iter().any(|c| c.strict)
        && !attained_on_face(constraints, coeffs, constant, &value, n)?
    {
        let not_attained = "the optimum is not attained (the boundary is strict)".to_string();
        note = Some(match note {
            Some(existing) => format!("{existing}; {not_attained}"),
            None => not_attained,
        });
    }
    if let Some(note) = note {
        notes.push(note);
    }
    // The points to list: the face's corners ascending, or — a face without a corner, a line
    // or a plane — the one optimal point the program found.
    let ctx = new_context();
    let mut entries = Vec::with_capacity(corners.len() + 1);
    if corners.is_empty() {
        entries.push(corner_entry(&ctx, unknowns, &x)?);
    } else {
        for corner in &corners {
            entries.push(corner_entry(&ctx, unknowns, corner)?);
        }
    }
    entries.push(present(from_ex(&ctx.from_ratio(value))?));
    Ok(vector(entries))
}

/// Whether some point of the optimal face satisfies every strict constraint strictly: the
/// linear program that maximizes `t` under `t <= 1`, the closed rows, the face equation
/// `coeffs·x + constant = value` and each strict row `coeffs·x + constant >= t` — optimal
/// `t > 0` exactly when the optimum is attained. The unknowns are free variables (the solver
/// defaults them to `>= 0`).
fn attained_on_face(
    constraints: &[Constraint],
    coeffs: &[Q],
    constant: &Q,
    value: &Q,
    n: usize,
) -> Result<bool, EngineError> {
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
    // The face equation: coeffs·x = value - constant.
    let mut row = coeffs.to_vec();
    row.push(qi(0));
    lp = lp.eq(row, value - constant);
    let solution = lp.solve().map_err(math)?;
    match solution.status {
        LpStatus::Optimal => Ok(solution.objective.is_some_and(|t| t > qi(0))),
        // The face is non-empty and `t = 0` fits it, so this cannot happen.
        LpStatus::Infeasible => Ok(false),
        // `t` is bounded in [0, 1] and no budget is set, so neither can happen.
        LpStatus::Unbounded | LpStatus::BudgetExhausted => Err(EngineError::Internal(
            "maximize: the attainment program is bounded and unbudgeted".into(),
        )),
    }
}
