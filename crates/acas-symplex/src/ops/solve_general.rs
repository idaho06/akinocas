//! General solve: every solution of one periodic equation, as families in an integer
//! parameter, or the solutions in an interval — the limits given, or the range the request
//! declares for the unknown when it has two finite ends. A periodic equation — the unknown
//! inside an angle function, or inside an exponential or hyperbolic function or in the exponent
//! of a constant-base power, for a complex unknown or when the argument or exponent holds the
//! imaginary unit — is solved with symplex's general solver, each family presented as one
//! `unknown = value` result; any other equation answers what [`super::solve`] answers, with a
//! warning when that answer lists only the principal solutions. A solution outside what the
//! request declares for the unknown, or where the typed equation is undefined, or not real for
//! an unknown declared real or narrower, is left out and counted in the message (see
//! [`super::declared`], [`super::conditions`]). With an interval, the solution set is
//! intersected with the window and listed ascending, one result per solution. One equation
//! only: a system, an inequality, a condition joined by `and`/`or` and `≠` are refused.

use acas_i18n::Text;
use std::cmp::Ordering;

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::vector;
use acas_expr::{Expr, Head, Name};
use symplex::assumptions::{Assumption, Props};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::errors::{ErrorKind, SymplexError};
use symplex::expr::Ex;
use symplex::polysys::GeneralSolution;

use crate::context::{declare_except, declare_forced, free_names, math, new_context, to_ex};
use crate::present::contains_sym;

use super::angle_scale::AngleScale;
use super::declared::{Declared, complex_for, declared_answer};
use super::families;
use super::solve::{
    self, Equation, PeriodicKind, SolveFindings, SystemAnalysis, equation, is_vector, no_solutions,
    periodic_kind, readable, refuse_held_list, single_analysis, solution_output,
    substitute_constants, unknown_of,
};

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::SolveGeneral)]
}

/// The refusal of anything but one equation.
const ONE_EQUATION: &str = "general solve takes one equation; use solve";

/// The warning for an angle-periodic equation: an interval lists the other, real, solutions.
const PRINCIPAL_ONLY_WARNING: &str = "periodic equation: only its principal solutions are \
                                     listed; give an interval to list the others";

/// The warning for an equation periodic only through the complex-domain cases: an interval
/// lists real solutions only, so it is not suggested.
const COMPLEX_ONLY_WARNING: &str = "only the principal solutions are listed";

/// The most solutions an interval answer lists.
const MAX_INTERVAL_SOLUTIONS: usize = 1000;

/// Solves one equation for every solution of the unknown — `var`, else the only free variable
/// (see [`unknown_of`]). A non-relation expression `e` is solved as `e = 0`. With an interval,
/// the solutions in it are listed and cut by the declaration (see [`solve_in_interval`]).
/// Without one, a periodic equation whose unknown declares a range with two finite ends lists
/// the solutions in that range (see [`solve_in_declared`]); any other periodic equation gives
/// its families through the declaration (see [`super::declared`]), and a non-periodic one what
/// [`solve::run`] answers, as does a periodic one whose families the general solver
/// does not give or cannot write (see [`solve_answer`]).
///
/// `analysis` is handed the built system the special-values analysis reads (see
/// [`super::special_values::solve_warning`]) on every answering path: the families, the lists
/// and the no-solution answer hand over the prepared equation, and the paths falling back to
/// Solve's answer hand over Solve's own.
pub(crate) fn run(
    expr: &Expr,
    var: Option<&Name>,
    interval: Option<&(Expr, Expr)>,
    settings: &EvalSettings,
    findings: &mut SolveFindings,
) -> EngineResponse {
    let equation_ast = one_equation(expr)?;
    refuse_held_list(expr)?;
    // A piecewise condition with an undefined side has no truth value: the equation is echoed
    // as typed rather than solved on a condition symplex would decide (see
    // [`super::piecewise::holds_undefined`]).
    if super::piecewise::holds_undefined(expr, settings) {
        return Ok(EngineOutput {
            results: vec![expr.clone()],
            note: None,
            warning: None,
        });
    }
    let vars: Vec<Name> = var.cloned().into_iter().collect();
    let unknown = unknown_of(expr, &vars)?;
    if let Some((lower, upper)) = interval {
        let answer = solve_in_interval(
            expr,
            &equation_ast,
            unknown,
            lower,
            upper,
            settings,
            &mut findings.holds_where,
        )?;
        // The list holds the solutions for general parameter values, so the equation goes to
        // the special-values analysis. Without a parameter there is nothing to analyse, and an
        // equation that cannot be prepared hands over nothing: the analysis never fails the
        // request.
        if free_names(expr).iter().any(|name| *name != unknown)
            && let Ok((ctx, equation_ex)) = prepare(expr, &equation_ast, unknown, settings, false)
        {
            findings.system = Some(prepared_analysis(expr, unknown, &ctx, &equation_ex));
        }
        return Ok(answer);
    }
    let Some(periodic) = periodic_equation(expr, &equation_ast, unknown, settings)? else {
        // Solve's own answer cuts by the declaration itself.
        return solve::run_with_analysis(expr, expr, &vars, settings, findings);
    };
    // The prepared equation, handed to the special-values analysis on every answer below but
    // the fall-back to Solve's, which hands over its own.
    let prepared = prepared_analysis(expr, unknown, &periodic.0, &periodic.1);
    // A range with two finite ends declared for the unknown is the interval to list the
    // solutions in; when they cannot be listed there, the answer falls through.
    if let Some(answer) = solve_in_declared(
        expr,
        &equation_ast,
        unknown,
        settings,
        &mut findings.holds_where,
    )? {
        findings.system = Some(prepared);
        return Ok(answer);
    }
    match general_solution(expr, &equation_ast, unknown, settings, periodic)? {
        (ctx, Ok(general)) if readable(&general.solutions) => {
            let (values, _) = family_values(&ctx, &general, expr)?;
            findings.system = Some(prepared);
            declared_answer(
                settings,
                unknown,
                values,
                None,
                expr,
                &mut findings.holds_where,
                solution_output,
            )
        }
        (_, Err(e)) if e.kind() == ErrorKind::NoSolution => {
            findings.system = Some(prepared);
            no_solutions()
        }
        _ => solve_answer(expr, &vars, settings, findings),
    }
}

/// [`single_analysis`] of an equation the general solver prepared in `ctx`.
fn prepared_analysis(
    expr: &Expr,
    unknown: &str,
    ctx: &Context,
    equation_ex: &Ex,
) -> SystemAnalysis {
    single_analysis(
        expr,
        unknown,
        ctx.clone(),
        equation_ex.clone(),
        ctx.symbol(unknown),
    )
}

/// The general solver's answer and the context its values live in.
type Solved = (Context, Result<GeneralSolution, SymplexError>);

/// The equation as `l - r`, simplified, in a new context: the unknown declared real, or complex
/// when `complex`, whatever range the request declares for it — the declaration cuts the
/// answer, not the solve (see [`run`]) — and the other names keeping theirs.
fn prepare(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
    complex: bool,
) -> Result<(Context, Ex), EngineError> {
    let ctx = new_context();
    if complex {
        declare_except(&ctx, expr, settings, &[unknown])?;
    } else {
        declare_forced(&ctx, expr, settings, unknown, &[Assumption::Real])?;
    }
    let simplified = equation_ast.to_ex(&ctx)?.simplify();
    Ok((ctx, simplified))
}

/// The equation prepared for the general solver (see [`prepare`]), complex when
/// [`complex_for`] the unknown; `None` when it is not periodic in the unknown (see
/// [`periodic_kind`]).
fn periodic_equation(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
) -> Result<Option<(Context, Ex)>, EngineError> {
    let complex = complex_for(settings, unknown);
    let (ctx, simplified) = prepare(expr, equation_ast, unknown, settings, complex)?;
    Ok(periodic_kind(&simplified, unknown, complex).map(|_| (ctx, simplified)))
}

/// Runs the general solver on the `periodic` equation (see [`solve_as_written`]), and on its
/// scaled form (see [`AngleScale`]) when it cannot solve the equation as written.
fn general_solution(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
    periodic: (Context, Ex),
) -> Result<Solved, EngineError> {
    let direct = solve_as_written(expr, equation_ast, unknown, settings, periodic)?;
    if !matches!(direct.1, Err(SymplexError::ComputationFailed { .. })) {
        return Ok(direct);
    }
    let Some(scale) = AngleScale::of(expr, unknown) else {
        return Ok(direct);
    };
    let scaled_ast = equation(&scale.equation)?;
    let Some(scaled) = periodic_equation(&scale.equation, &scaled_ast, unknown, settings)? else {
        return Ok(direct);
    };
    match solve_as_written(&scale.equation, &scaled_ast, unknown, settings, scaled)? {
        (ctx, Ok(mut general)) => {
            general.solutions = scale.unscale(&ctx, &general.solutions)?;
            Ok((ctx, Ok(general)))
        }
        _ => Ok(direct),
    }
}

/// Runs the general solver on the `periodic` equation, and again with the unknown complex when
/// a parameter keeps it from deciding a real family.
fn solve_as_written(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
    (ctx, simplified): (Context, Ex),
) -> Result<Solved, EngineError> {
    let solved = simplified.solve_general(&ctx.symbol(unknown));
    // `sin(x) = a` has no real family symplex can decide, but a complex one.
    if matches!(solved, Err(SymplexError::ComputationFailed { .. }))
        && !complex_for(settings, unknown)
        && free_names(expr).iter().any(|name| *name != unknown)
    {
        let (ctx, simplified) = prepare(expr, equation_ast, unknown, settings, true)?;
        let solved = simplified.solve_general(&ctx.symbol(unknown));
        return Ok((ctx, solved));
    }
    Ok((ctx, solved))
}

/// Solves the equation in the closed interval `[lower, upper]`: the limits converted like the
/// equation and checked (see [`check_limits`]), the solution set intersected with the window
/// and listed ascending, one `unknown = value` result per solution, then cut by what the
/// request declares for the unknown (see [`declared_answer`]). A set symplex cannot list is
/// tried again in the scaled unknown (see [`AngleScale`]).
fn solve_in_interval(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    lower: &Expr,
    upper: &Expr,
    settings: &EvalSettings,
    holds_where: &mut Vec<Expr>,
) -> EngineResponse {
    let window = window_context(expr, equation_ast, unknown, lower, upper, settings)?;
    check_limits(&window.lo_ex, &window.hi_ex)?;
    match list_solutions(expr, unknown, &window, IntervalKind::Closed)? {
        Some(values) if values.len() > MAX_INTERVAL_SOLUTIONS => Err(too_many_solutions()),
        Some(values) => listed_answer(unknown, values, settings, expr, holds_where),
        // symplex does not enumerate very many solutions, so "not known" gives way to the
        // too-many refusal when the families show that this is why.
        None if interval_holds_too_many(
            expr,
            equation_ast,
            unknown,
            &window.lo_ex,
            &window.hi_ex,
            settings,
        ) =>
        {
            Err(too_many_solutions())
        }
        None => Err(EngineError::Unsupported(text!(
            "msg-engine-interval-unknown",
            "the solutions in this interval are not known"
        ))),
    }
}

/// The solutions in the range the request declares for the unknown, when it declares two
/// finite ends: the window of an interval solve with the declaration's open or closed ends,
/// so an open end is not a solution, listed ascending with no message about what is outside.
/// `None` when the declaration has not two ends, or the solutions in the range cannot be
/// listed, so the answer falls through to the families or Solve's own.
fn solve_in_declared(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
    holds_where: &mut Vec<Expr>,
) -> Result<Option<EngineOutput>, EngineError> {
    let Some((lower, upper, kind)) =
        Declared::of(settings, unknown).and_then(|declared| declared.range())
    else {
        return Ok(None);
    };
    let window = window_context(expr, equation_ast, unknown, &lower, &upper, settings)?;
    if check_limits(&window.lo_ex, &window.hi_ex).is_err() {
        return Ok(None);
    }
    match list_solutions(expr, unknown, &window, kind)? {
        // The window holds the range; the declaration can ask for an integer too. Too many
        // to list falls through to the families, like a set symplex cannot list.
        Some(values) if values.len() <= MAX_INTERVAL_SOLUTIONS => {
            listed_answer(unknown, values, settings, expr, holds_where).map(Some)
        }
        _ => Ok(None),
    }
}

/// The listed solutions of a window answered: one result per solution, cut by what the
/// request declares for the unknown and by the equation's conditions, or the
/// no-solutions note when none stays.
fn listed_answer(
    unknown: &str,
    values: Vec<Ex>,
    settings: &EvalSettings,
    expr: &Expr,
    holds_where: &mut Vec<Expr>,
) -> EngineResponse {
    declared_answer(
        settings,
        unknown,
        values,
        None,
        expr,
        holds_where,
        interval_results,
    )
}

/// A window solve's context and its equation and two ends converted in it.
struct Window {
    /// The context the equation and the ends live in.
    ctx: Context,
    /// The equation as `l - r`.
    equation_ex: Ex,
    /// The window's lower end.
    lo_ex: Ex,
    /// The window's upper end.
    hi_ex: Ex,
}

/// The window of a solve: the unknown declared real in either domain — a window lists real
/// solutions only — and the names that appear only in an end declared too, so every expression
/// converts in the same context.
fn window_context(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    lower: &Expr,
    upper: &Expr,
    settings: &EvalSettings,
) -> Result<Window, EngineError> {
    let ctx = new_context();
    let names = vector(vec![expr.clone(), lower.clone(), upper.clone()]);
    declare_forced(&ctx, &names, settings, unknown, &[Assumption::Real])?;
    let equation_ex = equation_ast.to_ex(&ctx)?;
    let lo_ex = to_ex(&ctx, lower)?.simplify();
    let hi_ex = to_ex(&ctx, upper)?.simplify();
    Ok(Window {
        ctx,
        equation_ex,
        lo_ex,
        hi_ex,
    })
}

/// The solutions of the window's equation in the window from `lo_ex` to `hi_ex` of `kind`,
/// tried again in the scaled unknown when symplex cannot list them as written (see
/// [`AngleScale`]; the scale is positive, so the ends and their order stand). `None` when
/// symplex cannot list them — whether that means too many or not known is the caller's to
/// decide.
fn list_solutions(
    expr: &Expr,
    unknown: &str,
    window: &Window,
    kind: IntervalKind,
) -> Result<Option<Vec<Ex>>, EngineError> {
    let ctx = &window.ctx;
    let var_ex = ctx.symbol(unknown);
    let mut solutions = finite_solutions(
        ctx,
        &window.equation_ex,
        &var_ex,
        &window.lo_ex,
        &window.hi_ex,
        kind,
    );
    if solutions.is_none()
        && let Some(scale) = AngleScale::of(expr, unknown)
    {
        let scaled_ex = equation(&scale.equation)?.to_ex(ctx)?;
        let lo = scale.scale(ctx, &window.lo_ex)?;
        let hi = scale.scale(ctx, &window.hi_ex)?;
        if let Some(values) = finite_solutions(ctx, &scaled_ex, &var_ex, &lo, &hi, kind) {
            solutions = Some(scale.unscale(ctx, &values)?);
        }
    }
    Ok(solutions)
}

/// The solutions of `equation_ex = 0` in the window from `lo_ex` to `hi_ex` of `kind`, when
/// symplex can list them. Solutions that can only be written with one of symplex's own symbols
/// count as not listed.
fn finite_solutions(
    ctx: &Context,
    equation_ex: &Ex,
    var_ex: &Ex,
    lo_ex: &Ex,
    hi_ex: &Ex,
    kind: IntervalKind,
) -> Option<Vec<Ex>> {
    let window = ctx.interval(lo_ex, hi_ex, kind);
    equation_ex
        .solve_as_set(var_ex)
        .intersection(&window)
        .simplify()
        .as_finite_set()
        .filter(|values| readable(values))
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
            return Err(EngineError::Unsupported(text!(
                "msg-engine-limits-real",
                "the limits must be real numbers"
            )));
        }
    }
    for limit in [lo_ex, hi_ex] {
        if limit.is_finite() == Some(false) {
            return Err(EngineError::Unsupported(text!(
                "msg-engine-limits-finite",
                "the limits must be finite"
            )));
        }
    }
    if let Some(Ordering::Greater) = lo_ex.compare_numeric(hi_ex) {
        return Err(EngineError::Unsupported(text!(
            "msg-engine-limits-order",
            "the lower limit is above the upper limit"
        )));
    }
    Ok(())
}

/// The refusal of an interval that would list more than [`MAX_INTERVAL_SOLUTIONS`] solutions.
fn too_many_solutions() -> EngineError {
    let max = MAX_INTERVAL_SOLUTIONS;
    EngineError::Unsupported(text!(
        "msg-engine-interval-many",
        "more than {max} solutions in this interval; give a shorter one",
        max
    ))
}

/// The solutions of an interval solve as one `unknown = value` result per solution, ascending
/// by numeric value, each cleaned (`simplify().ratsimp()`).
fn interval_results(unknown: &str, values: &[Ex]) -> EngineResponse {
    let mut keyed: Vec<(f64, Ex)> = values
        .iter()
        .map(|value| {
            let key = value.eval_f64().unwrap_or(f64::INFINITY);
            (key, value.clone())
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
    let Ok(Some(periodic)) = periodic_equation(expr, equation_ast, unknown, settings) else {
        return false;
    };
    let Ok((ctx, Ok(general))) = general_solution(expr, equation_ast, unknown, settings, periodic)
    else {
        return false;
    };
    family_values(&ctx, &general, expr).is_ok_and(|(values, param)| {
        families::estimate_in_interval(&values, &param, lo, hi) > MAX_INTERVAL_SOLUTIONS as f64
    })
}

/// The one equation, as its sides (see [`equation`]); anything else — a system, a vector
/// equality, a chain, a condition joined by `and`/`or`, or a relation [`equation`] refuses —
/// gets this operation's own refusal.
fn one_equation(expr: &Expr) -> Result<Equation<'_>, EngineError> {
    let refused = || EngineError::Unsupported(Text::new("msg-engine-one-equation", ONE_EQUATION));
    // [`equation`] reads these as an expression to equate to zero.
    let several = match expr {
        Expr::Node(Head::Vector | Head::Chain(_) | Head::And | Head::Or, _) => true,
        Expr::Node(Head::Eq, sides) => sides.iter().any(is_vector),
        _ => false,
    };
    if several {
        return Err(refused());
    }
    equation(expr).map_err(|_| refused())
}

/// This operation's own periodic warning, by the kind of periodicity: an interval lists the
/// other, real, solutions of an angle-periodic equation, but only real solutions of one
/// periodic through the complex-domain cases, so it is not suggested there.
fn general_periodic_warning(kind: PeriodicKind) -> Text {
    match kind {
        PeriodicKind::Angle => Text::new("msg-engine-principal-only", PRINCIPAL_ONLY_WARNING),
        PeriodicKind::ComplexOnly => Text::new("msg-engine-complex-only", COMPLEX_ONLY_WARNING),
    }
}

/// Solve's own answer for a periodic equation the general solver refuses, with this
/// operation's own periodic texts in place of Solve's (see [`general_periodic_warning`]).
/// The input is one equation, so [`solve::solve_equation`] answers what [`solve::run`] would
/// and hands over its own built system to `analysis`.
fn solve_answer(
    expr: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
    findings: &mut SolveFindings,
) -> EngineResponse {
    solve::solve_equation(expr, vars, settings, general_periodic_warning, findings)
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
