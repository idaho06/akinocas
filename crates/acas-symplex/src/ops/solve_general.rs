//! General solve: every solution of one periodic equation, as families in an integer
//! parameter, or the solutions in a closed interval. An equation whose simplified form keeps
//! the unknown inside an angle function is solved with symplex's general solver, each family
//! presented as one `unknown = value` result; any other equation answers what [`super::solve`]
//! answers, with a warning when that answer lists only the principal solutions. With an
//! interval, the solution set is intersected with the closed window and listed ascending, one
//! result per solution. One equation only: a system, an inequality and `≠` are refused.

use std::cmp::Ordering;

use acas_engine::{
    Capability, Domain, EngineError, EngineResponse, EvalSettings, OpKind, VarDomain,
};
use acas_expr::build::vector;
use acas_expr::{Expr, Head, Name};
use symplex::assumptions::{Assumption, Props};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::polysys::GeneralSolution;

use crate::context::{declare_except, declare_forced, free_names, math, new_context, to_ex};
use crate::present::contains_sym;

use super::angle_scale::AngleScale;
use super::families;
use super::solve::{
    self, Equation, equation, is_periodic, is_vector, no_solutions, solution_output,
    substitute_constants, unknown_of,
};

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::SolveGeneral)]
}

/// The refusal of anything but one equation.
const ONE_EQUATION: &str = "general solve takes one equation; use solve";

/// The warning of an answer that lists only the principal solutions of a periodic equation.
const PRINCIPAL_ONLY_WARNING: &str = "periodic equation: only its principal solutions are \
                                     listed; give an interval to list the others";

/// The most solutions an interval answer lists.
const MAX_INTERVAL_SOLUTIONS: usize = 1000;

/// Solves one equation for every solution of the unknown — `var`, else the only free variable
/// (see [`unknown_of`]). A non-relation expression `e` is solved as `e = 0`. With an interval,
/// the solutions in it are listed (see [`solve_in_interval`]). Without one, a periodic equation
/// gives its families and any other equation what [`solve::run`] answers, as does a periodic
/// one the general solver refuses (see [`solve_answer`]).
pub(crate) fn run(
    expr: &Expr,
    var: Option<&Name>,
    interval: Option<&(Expr, Expr)>,
    settings: &EvalSettings,
) -> EngineResponse {
    let equation_ast = one_equation(expr)?;
    let vars: Vec<Name> = var.cloned().into_iter().collect();
    let unknown = unknown_of(expr, &vars)?;
    if let Some((lower, upper)) = interval {
        return solve_in_interval(expr, &equation_ast, unknown, lower, upper, settings);
    }
    match attempt(expr, &equation_ast, unknown, settings)? {
        Attempt::NotPeriodic => solve::run(expr, expr, &vars, settings),
        Attempt::Solved(ctx, Ok(general)) => {
            let (values, _) = family_values(&ctx, &general, expr)?;
            solution_output(unknown, &values)
        }
        Attempt::Solved(_, Err(SymplexError::NoSolution { .. })) => no_solutions(),
        Attempt::Solved(..) => solve_answer(expr, &vars, settings),
    }
}

/// What the general solver makes of an equation.
enum Attempt {
    /// The equation is not periodic in the unknown, so the solver is not asked.
    NotPeriodic,
    /// The solver's answer and the context its values live in.
    Solved(Context, Result<GeneralSolution, SymplexError>),
}

/// Runs the general solver on a periodic equation (see [`attempt_as_written`]), and on its
/// scaled form (see [`AngleScale`]) when it cannot solve the equation as written.
fn attempt(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
) -> Result<Attempt, EngineError> {
    let direct = attempt_as_written(expr, equation_ast, unknown, settings)?;
    if !matches!(
        direct,
        Attempt::Solved(_, Err(SymplexError::ComputationFailed { .. }))
    ) {
        return Ok(direct);
    }
    let Some(scale) = AngleScale::of(expr, unknown, settings) else {
        return Ok(direct);
    };
    let scaled_ast = equation(&scale.equation)?;
    match attempt_as_written(&scale.equation, &scaled_ast, unknown, settings)? {
        Attempt::Solved(ctx, Ok(mut general)) => {
            general.solutions = scale.unscale(&ctx, &general.solutions, settings)?;
            Ok(Attempt::Solved(ctx, Ok(general)))
        }
        _ => Ok(direct),
    }
}

/// Runs the general solver on a periodic equation: the unknown declared real, or complex when
/// [`unknown_is_complex`], its own declared range ignored and the other names keeping theirs.
fn attempt_as_written(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
) -> Result<Attempt, EngineError> {
    let prepare = |complex: bool| -> Result<(Context, Ex), EngineError> {
        let ctx = new_context();
        if complex {
            declare_except(&ctx, expr, settings, &[unknown])?;
        } else {
            declare_forced(&ctx, expr, settings, unknown, &[Assumption::Real])?;
        }
        let simplified = equation_ast.to_ex(&ctx, settings)?.simplify();
        Ok((ctx, simplified))
    };
    let complex = unknown_is_complex(unknown, settings);
    let (ctx, simplified) = prepare(complex)?;
    if !is_periodic(&simplified, unknown) {
        return Ok(Attempt::NotPeriodic);
    }
    let solved = simplified.solve_general(&ctx.symbol(unknown));
    // `sin(x) = a` has no real family symplex can decide, but a complex one.
    if matches!(solved, Err(SymplexError::ComputationFailed { .. }))
        && !complex
        && free_names(expr).iter().any(|name| *name != unknown)
    {
        let (ctx, simplified) = prepare(true)?;
        let solved = simplified.solve_general(&ctx.symbol(unknown));
        return Ok(Attempt::Solved(ctx, solved));
    }
    Ok(Attempt::Solved(ctx, solved))
}

/// Solves the equation in the closed interval `[lower, upper]`: the unknown declared real in
/// either domain, the limits converted like the equation and checked (see [`check_limits`]),
/// the solution set intersected with the interval window and listed ascending, one
/// `unknown = value` result per solution. A set symplex cannot list is tried again in the
/// scaled unknown (see [`AngleScale`]).
fn solve_in_interval(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    lower: &Expr,
    upper: &Expr,
    settings: &EvalSettings,
) -> EngineResponse {
    let ctx = new_context();
    // The unknown is real in an interval solve, also in the complex domain: the window lists
    // real solutions only. Names that appear only in a limit are declared too, so every
    // expression converts in the same context.
    let names = vector(vec![expr.clone(), lower.clone(), upper.clone()]);
    declare_forced(&ctx, &names, settings, unknown, &[Assumption::Real])?;
    let equation_ex = equation_ast.to_ex(&ctx, settings)?;
    let lo_ex = to_ex(&ctx, lower, settings)?.simplify();
    let hi_ex = to_ex(&ctx, upper, settings)?.simplify();

    check_limits(&lo_ex, &hi_ex)?;

    let var_ex = ctx.symbol(unknown);
    let mut solutions = finite_solutions(&ctx, &equation_ex, &var_ex, &lo_ex, &hi_ex);
    if solutions.is_none()
        && let Some(scale) = AngleScale::of(expr, unknown, settings)
    {
        let scaled_ex = equation(&scale.equation)?.to_ex(&ctx, settings)?;
        let lo = scale.scale(&ctx, &lo_ex, settings)?;
        let hi = scale.scale(&ctx, &hi_ex, settings)?;
        if let Some(values) = finite_solutions(&ctx, &scaled_ex, &var_ex, &lo, &hi) {
            solutions = Some(scale.unscale(&ctx, &values, settings)?);
        }
    }

    match solutions {
        Some(values) if values.is_empty() => no_solutions(),
        Some(values) if values.len() > MAX_INTERVAL_SOLUTIONS => Err(too_many_solutions()),
        Some(values) => interval_results(unknown, values),
        // symplex does not enumerate very many solutions, so "not known" gives way to the
        // too-many refusal when the families show that this is why.
        None if interval_holds_too_many(expr, equation_ast, unknown, &lo_ex, &hi_ex, settings) => {
            Err(too_many_solutions())
        }
        None => Err(EngineError::Unsupported(
            "the solutions in this interval are not known".into(),
        )),
    }
}

/// The solutions of `equation_ex = 0` in the closed window, when symplex can list them.
fn finite_solutions(
    ctx: &Context,
    equation_ex: &Ex,
    var_ex: &Ex,
    lo_ex: &Ex,
    hi_ex: &Ex,
) -> Option<Vec<Ex>> {
    let window = ctx.interval(lo_ex, hi_ex, IntervalKind::Closed);
    equation_ex
        .solve_as_set(var_ex)
        .intersection(&window)
        .simplify()
        .as_finite_set()
}

/// The limits checked in order — a real number, then finite, then lower not above upper — each
/// check over both limits before the next, so a failure of an earlier check reports its own
/// message whatever the other limit does. `inf` is extended real rather than real, so it
/// passes the first check and fails the second.
fn check_limits(lo_ex: &Ex, hi_ex: &Ex) -> Result<(), EngineError> {
    for limit in [lo_ex, hi_ex] {
        if !limit.is_constant()
            || limit.is_real() != Some(true) && limit.query(Props::EXTENDED_REAL) != Some(true)
        {
            return Err(EngineError::Unsupported(
                "the limits must be real numbers".into(),
            ));
        }
    }
    for limit in [lo_ex, hi_ex] {
        if limit.is_finite() == Some(false) {
            return Err(EngineError::Unsupported("the limits must be finite".into()));
        }
    }
    if let Some(Ordering::Greater) = lo_ex.compare_numeric(hi_ex) {
        return Err(EngineError::Unsupported(
            "the lower limit is above the upper limit".into(),
        ));
    }
    Ok(())
}

/// The refusal of an interval that would list more than [`MAX_INTERVAL_SOLUTIONS`] solutions.
fn too_many_solutions() -> EngineError {
    EngineError::Unsupported(format!(
        "more than {MAX_INTERVAL_SOLUTIONS} solutions in this interval; give a shorter one"
    ))
}

/// The solutions of an interval solve as one `unknown = value` result per solution, ascending
/// by numeric value, each cleaned (`simplify().ratsimp()`).
fn interval_results(unknown: &str, values: Vec<Ex>) -> EngineResponse {
    let mut keyed: Vec<(f64, Ex)> = values
        .into_iter()
        .map(|value| {
            let key = value.eval_f64().unwrap_or(f64::INFINITY);
            (key, value)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let cleaned: Vec<Ex> = keyed
        .into_iter()
        .map(|(_, value)| value.simplify().ratsimp())
        .collect();
    solution_output(unknown, &cleaned)
}

/// Whether the equation's families hold more than [`MAX_INTERVAL_SOLUTIONS`] solutions in
/// `[lo_ex, hi_ex]` (see [`families::estimate_in_interval`]). `false` when there are no
/// families or a limit does not evaluate numerically.
fn interval_holds_too_many(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    lo_ex: &Ex,
    hi_ex: &Ex,
    settings: &EvalSettings,
) -> bool {
    let (Ok(lo), Ok(hi)) = (lo_ex.eval_f64(), hi_ex.eval_f64()) else {
        return false;
    };
    let Ok(Attempt::Solved(ctx, Ok(general))) = attempt(expr, equation_ast, unknown, settings)
    else {
        return false;
    };
    family_values(&ctx, &general, expr).is_ok_and(|(values, param)| {
        families::estimate_in_interval(&values, &param, lo, hi) > MAX_INTERVAL_SOLUTIONS as f64
    })
}

/// The one equation, as its sides (see [`equation`]); anything else — a system, a vector
/// equality, a chain or a relation [`equation`] refuses — gets this operation's own refusal.
fn one_equation(expr: &Expr) -> Result<Equation<'_>, EngineError> {
    let refused = || EngineError::Unsupported(ONE_EQUATION.into());
    // [`equation`] reads these as an expression to equate to zero.
    let several = match expr {
        Expr::Node(Head::Vector | Head::Chain(_), _) => true,
        Expr::Node(Head::Eq, sides) => sides.iter().any(is_vector),
        _ => false,
    };
    if several {
        return Err(refused());
    }
    equation(expr).map_err(|_| refused())
}

/// Whether the unknown is complex for the request: the complex domain or the request's own
/// declaration for it.
fn unknown_is_complex(unknown: &str, settings: &EvalSettings) -> bool {
    settings.domain == Domain::Complex
        || settings
            .assumptions
            .iter()
            .any(|a| a.var.as_str() == unknown && matches!(a.domain, VarDomain::Complex))
}

/// Solve's own answer for a periodic equation, its warning replaced by this operation's: Solve
/// warns exactly when it lists principal solutions.
fn solve_answer(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    let mut output = solve::run(expr, expr, vars, settings)?;
    if output.warning.is_some() {
        output.warning = Some(PRINCIPAL_ONLY_WARNING.into());
    }
    Ok(output)
}

/// The cleaned family values of a general solution and the integer parameter they are
/// presented in. Every parameter of the solution — taken from the solution itself, never
/// matched by name, so the equation's own `n` is not touched — is replaced by one integer
/// parameter (see [`parameter_name`]). Each value is cleaned (`simplify().ratsimp()`), exact
/// duplicates drop out, and the survivors are merged (see [`families::merge`]).
fn family_values(
    ctx: &Context,
    general: &GeneralSolution,
    expr: &Expr,
) -> Result<(Vec<Ex>, Ex), EngineError> {
    let symbol = ctx
        .symbol_with(&parameter_name(expr), &[Assumption::Integer])
        .map_err(math)?;
    let constants: Vec<(Ex, Ex)> = general
        .parameters
        .iter()
        .map(|from| (from.clone(), symbol.clone()))
        .collect();
    let mut values: Vec<Ex> = Vec::with_capacity(general.solutions.len());
    for solution in &general.solutions {
        let value = substitute_constants(solution, &constants)
            .simplify()
            .ratsimp();
        if !values.contains(&value) {
            values.push(value);
        }
    }
    let values = families::merge(values, &symbol);
    Ok((values, symbol))
}

/// The name of the integer parameter the families are presented in: `@n1`, or the first
/// `@nk` (k = 1, 2, …) the expression does not contain.
fn parameter_name(expr: &Expr) -> String {
    let mut k = 1;
    loop {
        let name = format!("@n{k}");
        if !contains_sym(expr, &name) {
            return name;
        }
        k += 1;
    }
}
