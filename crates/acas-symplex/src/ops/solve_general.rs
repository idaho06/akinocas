//! General solve: every solution of one periodic equation, as families in the integer
//! parameter `@n1`. An equation whose simplified form keeps the unknown inside an angle
//! function is solved with symplex's general solver, each family presented as one
//! `unknown = value` result; any other equation answers what [`super::solve`] answers, with a
//! warning when that answer lists only the principal solutions. One equation only: a system,
//! an inequality and `≠` are refused, and an interval is not available yet. The unknown is
//! declared real in the real domain, complex in the complex domain or when the request
//! declares it complex, its own declared range ignored. The families are presented in the
//! first `@nk` the expression does not contain.

use acas_engine::{
    Capability, Domain, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind, VarDomain,
};
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head, Name};
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::polysys::GeneralSolution;

use crate::context::{declare_forced, free_names, from_ex, math, new_context};
use crate::present::contains_sym;

use super::families;
use super::solve::{
    self, equation, is_vector, no_solutions, solution_entry, substitute_constants, unknown_of,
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

/// Solves one equation for every solution of the unknown — `var`, else the only free variable
/// (see [`unknown_of`]). A non-relation expression `e` is solved as `e = 0`. When the equation
/// is periodic in the unknown (see [`is_periodic`]), symplex's general solver gives the
/// solution families, each presented as one `unknown = value` result in an integer parameter
/// (see [`families`]). Anything else answers what [`super::solve::run`] answers: a
/// non-periodic equation directly, an equation the general solver refuses through
/// [`solve_answer`], which warns when that answer lists only principal solutions.
pub(crate) fn run(
    expr: &Expr,
    var: Option<&Name>,
    interval: Option<&(Expr, Expr)>,
    settings: &EvalSettings,
) -> EngineResponse {
    if interval.is_some() {
        return Err(EngineError::Unsupported(
            "general solve with an interval is not available yet".into(),
        ));
    }
    one_equation(expr)?;
    let vars: Vec<Name> = var.cloned().into_iter().collect();
    let unknown = unknown_of(expr, &vars)?;
    let unknown_var = [Name::new(unknown)];
    let equation_ast = equation(expr)?;
    // The unknown is declared real in the real domain, complex in the complex domain or when
    // the request declares it complex; its own declared range is ignored and the other names
    // keep their declarations (see [`declare_unknown`]).
    let complex = settings.domain == Domain::Complex || declared_complex(unknown, settings);
    let ctx = new_context();
    declare_unknown(&ctx, expr, settings, unknown, complex)?;
    let equation_ex = equation_ast.to_ex(&ctx, settings)?;
    if !is_periodic(&equation_ex, unknown) {
        return solve::run(expr, &unknown_var, settings);
    }
    let var_ex = ctx.symbol(unknown);
    match equation_ex.simplify().solve_general(&var_ex) {
        Ok(general) => families(&ctx, &general, expr, unknown),
        Err(SymplexError::NoSolution { .. }) => no_solutions(),
        // A real unknown with other free names in the equation is retried complex in a fresh
        // context: `sin(x) = a` has no real family symplex can decide, but a complex one.
        Err(SymplexError::ComputationFailed { .. })
            if !complex && other_free_names(expr, unknown) =>
        {
            let retry_ctx = new_context();
            declare_unknown(&retry_ctx, expr, settings, unknown, true)?;
            let retry_ex = equation_ast.to_ex(&retry_ctx, settings)?;
            let retry_var = retry_ctx.symbol(unknown);
            match retry_ex.simplify().solve_general(&retry_var) {
                Ok(general) => families(&retry_ctx, &general, expr, unknown),
                Err(SymplexError::NoSolution { .. }) => no_solutions(),
                Err(_) => solve_answer(expr, &unknown_var, unknown, settings),
            }
        }
        Err(_) => solve_answer(expr, &unknown_var, unknown, settings),
    }
}

/// Refuses anything but one equation: a vector (a system), an equality of vectors, an
/// inequality, a chained relation and `≠`.
fn one_equation(expr: &Expr) -> Result<(), EngineError> {
    match expr {
        Expr::Node(Head::Vector, _) => Err(EngineError::Unsupported(ONE_EQUATION.into())),
        Expr::Node(Head::Eq, children) => match children.as_slice() {
            [lhs, rhs] if is_vector(lhs) || is_vector(rhs) => {
                Err(EngineError::Unsupported(ONE_EQUATION.into()))
            }
            _ => Ok(()),
        },
        Expr::Node(head, _) if head.is_relation() || matches!(head, Head::Chain(_)) => {
            Err(EngineError::Unsupported(ONE_EQUATION.into()))
        }
        _ => Ok(()),
    }
}

/// Whether the request declares the unknown complex.
fn declared_complex(unknown: &str, settings: &EvalSettings) -> bool {
    settings
        .assumptions
        .iter()
        .any(|a| a.var.as_str() == unknown && matches!(a.domain, VarDomain::Complex))
}

/// Declares the names of `expr` in `ctx` with the unknown forced real or complex (see
/// [`declare_forced`]): the unknown's own declared range is ignored, the other names keep
/// their declarations.
fn declare_unknown(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
    unknown: &str,
    complex: bool,
) -> Result<(), EngineError> {
    let forced: &[Assumption] = if complex {
        &[Assumption::Complex]
    } else {
        &[Assumption::Real]
    };
    declare_forced(ctx, expr, settings, unknown, forced)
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

/// Solve's own answer for the equation, with the warning that only the principal solutions
/// are listed when that answer is a non-empty list of `unknown = value` results whose values
/// are free of the unknown; an echoed equation or an empty answer keeps no warning.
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
/// symplex's order. Every parameter of the solution — taken from the solution itself, never
/// matched by name, so the equation's own `n` is not touched — is replaced by one integer
/// parameter, `@n1` or the first `@nk` the expression does not contain (see
/// [`parameter_name`]). Each value is cleaned (`simplify().ratsimp()`), exact duplicates drop
/// out, the survivors are merged (see [`families::merge`]), and the merged values are
/// presented as the results.
fn families(
    ctx: &Context,
    general: &GeneralSolution,
    expr: &Expr,
    unknown: &str,
) -> EngineResponse {
    let symbol = ctx
        .symbol_with(&parameter_name(expr), &[Assumption::Integer])
        .map_err(math)?;
    let constants: Vec<(Ex, Ex)> = general
        .parameters
        .iter()
        .map(|from| (from.clone(), symbol.clone()))
        .collect();
    // The family values, cleaned, in symplex's order, without exact duplicates; the list is
    // built before the entries are presented.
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
