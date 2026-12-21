//! General solve: every solution of one periodic equation, as families in an integer
//! parameter, or the solutions in a closed interval. An equation whose simplified form keeps
//! the unknown inside an angle function is solved with symplex's general solver, each family
//! presented as one `unknown = value` result; any other equation answers what [`super::solve`]
//! answers, with a warning when that answer lists only the principal solutions. With an
//! interval, the solution set is intersected with the closed window and listed ascending, one
//! result per solution. One equation only: a system, an inequality and `≠` are refused.

use std::cmp::Ordering;

use acas_engine::{
    Capability, Domain, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind, VarDomain,
};
use acas_expr::build::vector;
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head, Name};
use symplex::assumptions::{Assumption, Props};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::polysys::GeneralSolution;

use crate::context::{
    declare_except, declare_forced, free_names, from_ex, math, new_context, to_ex,
};
use crate::present::contains_sym;

use super::families;
use super::solve::{
    self, Equation, equation, is_vector, no_solutions, solution_entry, substitute_constants,
    unknown_of,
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
/// the solutions in the closed window are listed ascending (see [`solve_in_interval`]).
/// Without one, when the equation is periodic in the unknown (see [`is_periodic`]), symplex's
/// general solver gives the solution families, each presented as one `unknown = value` result
/// (see [`family_results`]). Anything else answers what [`super::solve::run`] answers: a
/// non-periodic equation directly, an equation the general solver refuses through
/// [`solve_answer`], which warns when that answer lists only principal solutions.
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
    let unknown_var = [Name::new(unknown)];
    let complex = unknown_is_complex(unknown, settings);

    let (ctx, equation_ex) = prepare_attempt(expr, &equation_ast, unknown, settings, complex)?;
    if !is_periodic(&equation_ex, unknown) {
        return solve::run(expr, &unknown_var, settings);
    }

    // The answer of one attempt for the general solver's result: the families of a solution,
    // the no-solutions note, or solve's own answer when symplex refuses.
    let dispatch =
        |ctx: &Context, solved: Result<GeneralSolution, SymplexError>| -> EngineResponse {
            match solved {
                Ok(general) => family_results(ctx, &general, expr, unknown),
                Err(SymplexError::NoSolution { .. }) => no_solutions(),
                Err(_) => solve_answer(expr, &unknown_var, unknown, settings),
            }
        };

    match solve_general_in(&ctx, &equation_ex, unknown) {
        // A real unknown with other free names in the equation is retried complex in a fresh
        // context: `sin(x) = a` has no real family symplex can decide, but a complex one.
        Err(SymplexError::ComputationFailed { .. })
            if !complex && other_free_names(expr, unknown) =>
        {
            let (retry_ctx, retry_ex) =
                prepare_attempt(expr, &equation_ast, unknown, settings, true)?;
            dispatch(&retry_ctx, solve_general_in(&retry_ctx, &retry_ex, unknown))
        }
        solved => dispatch(&ctx, solved),
    }
}

/// One general-solve attempt: a fresh context with the unknown declared complex when
/// `force_complex`, real otherwise — its own declared range ignored, the other names keeping
/// theirs — and the equation converted in it. `run` and the interval estimate share it so
/// declaration and conversion have one code path.
fn prepare_attempt(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
    force_complex: bool,
) -> Result<(Context, Ex), EngineError> {
    let ctx = new_context();
    if force_complex {
        declare_except(&ctx, expr, settings, &[unknown])?;
    } else {
        declare_forced(&ctx, expr, settings, unknown, &[Assumption::Real])?;
    }
    let equation_ex = equation_ast.to_ex(&ctx, settings)?;
    Ok((ctx, equation_ex))
}

/// The general solver run for one attempt — the unknown's symbol in the attempt's context, the
/// equation simplified and solved — kept in one place because every attempt makes the same
/// call.
fn solve_general_in(
    ctx: &Context,
    equation_ex: &Ex,
    unknown: &str,
) -> Result<GeneralSolution, SymplexError> {
    let var_ex = ctx.symbol(unknown);
    equation_ex.simplify().solve_general(&var_ex)
}

/// Solves the equation in the closed interval `[lower, upper]`: the unknown declared real in
/// either domain, the limits converted like the equation and checked (see [`check_limits`]),
/// the solution set intersected with the interval window and listed ascending, one
/// `unknown = value` result per solution.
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

    let window = ctx.interval(&lo_ex, &hi_ex, IntervalKind::Closed);
    let var_ex = ctx.symbol(unknown);
    let solutions = equation_ex
        .solve_as_set(&var_ex)
        .intersection(&window)
        .simplify()
        .as_finite_set();

    match solutions {
        Some(values) if values.is_empty() => no_solutions(),
        Some(values) if values.len() > MAX_INTERVAL_SOLUTIONS => Err(too_many_solutions()),
        Some(values) => interval_results(unknown, values),
        None => {
            // symplex cannot enumerate the intersection: when the equation has families and
            // the interval is long enough to hold more than MAX_INTERVAL_SOLUTIONS of them,
            // that refusal replaces "not known".
            if interval_holds_too_many(expr, equation_ast, unknown, &lo_ex, &hi_ex, settings) {
                Err(too_many_solutions())
            } else {
                Err(EngineError::Unsupported(
                    "the solutions in this interval are not known".into(),
                ))
            }
        }
    }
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

/// The values as one `unknown = value` result per value, in the order given; no note and no
/// warning — the presentation every solution list shares.
fn solution_output(unknown: &str, values: &[Ex]) -> EngineResponse {
    let results = values
        .iter()
        .map(|value| solution_entry(unknown, value))
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(EngineOutput {
        results,
        note: None,
        warning: None,
    })
}

/// Whether the equation's families hold more than [`MAX_INTERVAL_SOLUTIONS`] solutions in
/// `[lo_ex, hi_ex]`: the general solve runs as [`run`] runs it, and the cleaned family values
/// are counted in the interval (see [`families::estimate_in_interval`]). `false` when the
/// general solver refuses the equation or a value does not evaluate numerically.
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
    let Some((values, param)) = try_family_values(expr, equation_ast, unknown, settings) else {
        return false;
    };
    families::estimate_in_interval(&values, &param, lo, hi) > MAX_INTERVAL_SOLUTIONS as f64
}

/// The cleaned family values of the equation's general solution and the integer parameter they
/// are presented in, when the general solver succeeds: the same attempts [`run`] makes — the
/// unknown real, retried complex when a real unknown with other free names fails. `None` when
/// the equation is not periodic or the general solver refuses it.
fn try_family_values(
    expr: &Expr,
    equation_ast: &Equation,
    unknown: &str,
    settings: &EvalSettings,
) -> Option<(Vec<Ex>, Ex)> {
    let complex = unknown_is_complex(unknown, settings);
    let attempt = |force_complex: bool| -> Option<(Context, GeneralSolution)> {
        let (ctx, equation_ex) =
            prepare_attempt(expr, equation_ast, unknown, settings, force_complex).ok()?;
        if !is_periodic(&equation_ex, unknown) {
            return None;
        }
        let general = solve_general_in(&ctx, &equation_ex, unknown).ok()?;
        Some((ctx, general))
    };
    let (ctx, general) = match attempt(complex) {
        Some(found) => found,
        None if !complex && other_free_names(expr, unknown) => attempt(true)?,
        None => return None,
    };
    family_values(&ctx, &general, expr).ok()
}

/// The one equation, as its sides (see [`equation`]), or the refusal of anything but one
/// equation — a vector (a system), an equality of vectors, a chained relation, or a relation
/// [`equation`] refuses — every refusal with this operation's own message.
fn one_equation(expr: &Expr) -> Result<Equation<'_>, EngineError> {
    let refused = || EngineError::Unsupported(ONE_EQUATION.into());
    match expr {
        Expr::Node(Head::Vector, _) => Err(refused()),
        Expr::Node(Head::Eq, children) => match children.as_slice() {
            [lhs, rhs] if is_vector(lhs) || is_vector(rhs) => Err(refused()),
            _ => equation(expr).map_err(|_| refused()),
        },
        Expr::Node(Head::Chain(_), _) => Err(refused()),
        _ => equation(expr).map_err(|_| refused()),
    }
}

/// Whether the request declares the unknown complex.
fn declared_complex(unknown: &str, settings: &EvalSettings) -> bool {
    settings
        .assumptions
        .iter()
        .any(|a| a.var.as_str() == unknown && matches!(a.domain, VarDomain::Complex))
}

/// Whether the unknown is complex for the request: the complex domain or the request's own
/// declaration for it, real otherwise — its own declared range ignored.
fn unknown_is_complex(unknown: &str, settings: &EvalSettings) -> bool {
    settings.domain == Domain::Complex || declared_complex(unknown, settings)
}

/// Whether the equation has free names besides the unknown — the case a real unknown is
/// retried complex in.
fn other_free_names(expr: &Expr, unknown: &str) -> bool {
    free_names(expr).iter().any(|name| *name != unknown)
}

/// Whether the equation `equation_ex` (`l - r`) is periodic in the unknown: the simplified
/// equation has the unknown inside a call of an angle function (`sin`, `cos`, `tan`, `cot`,
/// `sec`, `csc`). `x + sin(x)^2 + cos(x)^2 - 2` simplifies to `x - 1` and is not periodic. A
/// simplified equation that does not convert back reads as not periodic.
pub(crate) fn is_periodic(equation_ex: &Ex, unknown: &str) -> bool {
    let Ok(simplified) = from_ex(&equation_ex.simplify()) else {
        return false;
    };
    unknown_in_angle_call(&simplified, unknown)
}

/// Whether `expr` keeps the unknown inside a call of an angle function.
fn unknown_in_angle_call(expr: &Expr, unknown: &str) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), children) if ANGLE_FUNCTIONS.contains(&name.as_str()) => {
            children.iter().any(|child| contains_sym(child, unknown))
        }
        Expr::Node(_, children) => children
            .iter()
            .any(|child| unknown_in_angle_call(child, unknown)),
        _ => false,
    }
}

/// Solve's own answer for the equation, with the principal-only warning when the answer is
/// a solution list (see [`is_solution_list`]).
fn solve_answer(
    expr: &Expr,
    vars: &[Name],
    unknown: &str,
    settings: &EvalSettings,
) -> EngineResponse {
    let mut output = solve::run(expr, vars, settings)?;
    if is_solution_list(&output, unknown) {
        output.warning = Some(PRINCIPAL_ONLY_WARNING.into());
    }
    Ok(output)
}

/// Whether `output` is a non-empty list of solutions: every result is the unknown equated to
/// a value free of it.
fn is_solution_list(output: &EngineOutput, unknown: &str) -> bool {
    !output.results.is_empty()
        && output.results.iter().all(|result| match result {
            Expr::Node(Head::Eq, sides) => match sides.as_slice() {
                [Expr::Sym(name), value] => {
                    name.as_str() == unknown && !contains_sym(value, unknown)
                }
                _ => false,
            },
            _ => false,
        })
}

/// The solution families of a general solution, as one `unknown = value` result per family in
/// symplex's order. The values are cleaned and merged (see [`family_values`]) and presented as
/// the results.
fn family_results(
    ctx: &Context,
    general: &GeneralSolution,
    expr: &Expr,
    unknown: &str,
) -> EngineResponse {
    let (values, _) = family_values(ctx, general, expr)?;
    solution_output(unknown, &values)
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
