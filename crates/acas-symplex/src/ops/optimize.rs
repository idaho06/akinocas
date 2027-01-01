//! `maximize(f, constraints)` and `minimize(f, constraints)`: a linear objective over linear
//! constraints, answered as one expression — the optimal corner points `[x = a, y = b]` in
//! ascending lexicographic order, then the value — with a note where the answer needs one.
//! The constraints are the exact half-spaces of [`super::linear`], an `and` among them reading
//! as a list and an `or` refused (see [`or_constraint_refusal`]). The closed linear program
//! gives the value and the verdict (no solution, unbounded, optimal); the optimal face — the
//! region cut by the objective equal to the value — gives the corner points and says whether
//! other points are optimal too; and a second linear program on that face decides whether a
//! strict constraint leaves the optimum unattained, since the polytope itself is closed.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{neg, sym, vector};
use acas_expr::{Expr, Head};
use acas_i18n::Text;
use symplex::errors::ErrorKind;
use symplex::expr::Ex;
use symplex::linprog::{LpProblem, LpSolution, LpStatus, Q, qi};
use symplex::polytope::{HalfSpace, Polytope};

use crate::context::{declare, free_names, from_ex, math, new_context, to_ex};
use crate::present::present;

use super::linear::{Constraint, constraints_of};
use super::lists::Remarks;
use super::region::{
    MAX_CANDIDATE_CORNERS, binomial_exceeds, corner_entry, strict_feasible, strictness_program,
    strictness_verdict,
};
use super::solve::no_solutions_note;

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

/// The refusal of an `or` among the constraints: the region of a linear program is one
/// intersection of half-spaces, which a union of conditions is not (see
/// [`OR_CONSTRAINT_REFUSAL`]).
fn or_constraint_refusal() -> EngineError {
    EngineError::Unsupported(Text::new("msg-engine-or-constraint", OR_CONSTRAINT_REFUSAL))
}

/// The refusal of an `or` among the constraints of `maximize`/`minimize` (see
/// [`or_constraint_refusal`]).
const OR_CONSTRAINT_REFUSAL: &str =
    "`or` cannot be used in the constraints of maximize or minimize";

/// The value of a `maximize`/`minimize` call whose arguments the command walk already
/// evaluated: the answer as one expression, with the note the answer carries pushed to
/// `remarks.notes` and the operands' calculus warnings to `remarks.warnings`. `None` — the
/// call stays unchanged — when the call does not have exactly two arguments.
pub(crate) fn eval(
    children: &[Expr],
    settings: &EvalSettings,
    direction: Direction,
    remarks: &mut Remarks,
) -> Result<Option<Expr>, EngineError> {
    let [objective, constraints] = children else {
        return Ok(None);
    };
    // The operand passes first: a vector relation such as `A . [x, y] <= b` reads element by
    // element only once the dot product is its vector.
    let objective =
        super::evaluate_operands(objective, &[], settings, Some(&mut remarks.warnings))?;
    let constraints =
        super::evaluate_operands(constraints, &[], settings, Some(&mut remarks.warnings))?;
    // The constraints as items: a vector's entries, or the one relation, chain or joined
    // condition itself.
    let items: &[Expr] = match &constraints {
        Expr::Node(Head::Vector, items) => items.as_slice(),
        other => std::slice::from_ref(other),
    };
    // The unknowns: the free names of the objective and the constraints, alphabetically.
    let mut free = free_names(&objective);
    free.extend(free_names(&constraints));
    let unknowns: Vec<&str> = free.into_iter().collect();
    if unknowns.is_empty() {
        let name = direction.name();
        return Err(EngineError::Unsupported(text!(
            "msg-engine-no-unknown",
            "{name}: the objective and the constraints name no unknown",
            name
        )));
    }
    let (coeffs, constant) =
        objective_coeffs(&objective, &constraints, &unknowns, settings, direction)?;
    let constraints = constraints_of(items, &unknowns, settings, or_constraint_refusal)?;
    optimize(
        &coeffs,
        &constant,
        &constraints,
        &unknowns,
        direction,
        &mut remarks.notes,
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
    let polytope = Polytope::from_exprs(&[ex], &vars).map_err(|error| match error.kind() {
        ErrorKind::InvalidArgument => {
            let name = direction.name();
            EngineError::Unsupported(text!(
                "msg-engine-objective-linear",
                "{name}: the objective must be linear in the unknowns with rational coefficients",
                name
            ))
        }
        _ => math(error),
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
    notes: &mut Vec<Text>,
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
        notes.push(no_solutions_note());
        return Ok(vector(Vec::new()));
    }
    if status == LpStatus::Unbounded {
        let (result, id, extremum) = match direction {
            Direction::Maximize => (sym("inf"), "msg-engine-no-maximum", "maximum"),
            Direction::Minimize => (neg(sym("inf")), "msg-engine-no-minimum", "minimum"),
        };
        // A name meant as a parameter is an unknown too, and can be why there is no optimum.
        let names = unknowns.join(", ");
        let english = format!("the objective has no {extremum} over the region; unknowns: {names}");
        notes.push(Text::new(id, english).arg("names", names));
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
        return Err(super::region::too_many_corners());
    }
    let mut halfspaces: Vec<HalfSpace> = constraints
        .iter()
        .map(|constraint| constraint.halfspace.clone())
        .collect();
    // The face equation as two opposite half-spaces.
    let face_eq = HalfSpace {
        coeffs: coeffs.to_vec(),
        constant: constant - &value,
    };
    halfspaces.push(face_eq.clone());
    halfspaces.push(face_eq.flipped());
    let face = Polytope::new(halfspaces).map_err(math)?;
    let mut corners = face.vertices().map_err(math)?;
    corners.sort();
    let bounded = face.is_bounded().map_err(math)?;
    // The note: a face of several corners has every point between them optimal, an unbounded
    // face has other optimal points besides its corners, and a single point is the unique
    // optimum.
    let mut note = match (bounded, corners.len()) {
        (true, 0 | 1) => None,
        (true, _) => Some(text!(
            "msg-engine-every-point",
            "every point between them is optimal"
        )),
        (false, _) => Some(text!(
            "msg-engine-face-unbounded",
            "the optimal face is unbounded; other points are optimal too"
        )),
    };
    // Strictness: the value is attained exactly when some point of the face satisfies every
    // strict constraint strictly.
    if constraints.iter().any(|c| c.strict)
        && !attained_on_face(constraints, coeffs, constant, &value, n)?
    {
        let not_attained = text!(
            "msg-engine-not-attained",
            "the optimum is not attained (the boundary is strict)"
        );
        note = Text::join(note.into_iter().chain([not_attained]), "; ");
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
    entries.push(present(from_ex(&ctx.from_rational(value))?));
    Ok(vector(entries))
}

/// Whether some point of the optimal face satisfies every strict constraint strictly: the
/// [`strictness_program`] with the face equation `coeffs·x + constant = value` added — optimal
/// `t > 0` exactly when the optimum is attained.
fn attained_on_face(
    constraints: &[Constraint],
    coeffs: &[Q],
    constant: &Q,
    value: &Q,
    n: usize,
) -> Result<bool, EngineError> {
    let mut lp = strictness_program(constraints, n);
    // The face equation: coeffs·x = value - constant.
    let mut row = coeffs.to_vec();
    row.push(qi(0));
    lp = lp.eq(row, value - constant);
    let solution = lp.solve().map_err(math)?;
    strictness_verdict(
        solution,
        "maximize: the attainment program is bounded and unbudgeted",
    )
}
