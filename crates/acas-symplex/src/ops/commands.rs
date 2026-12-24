//! Evaluation of the command-valued expression forms `solve(eq, vars)`, `factor(u)` and
//! `expand(u)` inside an expression: the walk in [`super::lists`] hands them here with their
//! arguments already evaluated, and their value replaces the call. Each evaluator returns
//! `None` — the call stays unchanged — when its arguments do not have its form.

use acas_engine::{EngineError, EvalSettings, FactorAmount};
use acas_expr::{Expr, Head, Name};

use super::lists::list_node;
use super::solve::is_vector;

// ---------------------------------------------------------------- solve

/// `solve(eq, vars)`: the solutions of `eq` for its unknowns as one expression (see
/// [`solutions_node`]). `vars` is a single symbol or a vector of symbols; any other shape
/// leaves the call unchanged. The solve itself is the operation's own (see [`super::solve`]);
/// a call it refuses comes back as its error.
pub(crate) fn eval_solve(
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let [eq, vars] = children else {
        return Ok(None);
    };
    let Some(unknowns) = unknowns_of(vars) else {
        return Ok(None);
    };
    // The refusal reads the equation as written: evaluating its operands replaces a
    // `rank`/`nullspace` call by its value for general parameters.
    super::solve::refuse_unknown_inside_rank_or_nullspace(eq, &unknowns)?;
    // The call has no channel for the calculus warnings, as it has none for the solve's own.
    let evaluated = super::evaluate_operands(eq, settings, Some(&mut Vec::new()))?;
    super::solve::refuse_absent_unknown(eq, &evaluated, &unknowns)?;
    let output = super::solve::run(&evaluated, eq, &unknowns, settings)?;
    Ok(Some(solutions_node(output.results)))
}

/// The unknowns of a `solve` call's second argument: a single symbol, or a vector of
/// symbols; `None` for any other shape.
fn unknowns_of(vars: &Expr) -> Option<Vec<Name>> {
    match vars {
        Expr::Sym(name) => Some(vec![name.clone()]),
        Expr::Node(Head::Vector, items) => items
            .iter()
            .map(|item| match item {
                Expr::Sym(name) => Some(name.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// The solutions of a `solve` call as one expression: a system's solution vectors — the one
/// vector itself, a list of them when there are several — and anything else, the solution
/// equations of one equation, as a list. No solution is the empty list.
fn solutions_node(results: Vec<Expr>) -> Expr {
    let system = !results.is_empty() && results.iter().all(is_vector);
    match results.as_slice() {
        [only] if system => only.clone(),
        _ => list_node(results),
    }
}

// ---------------------------------------------------------------- factor and expand

/// `factor(u)`: `u` run through the factor operation itself — Rational factoring with all
/// variables — and its result expression as the value. `None` when the call does not have
/// exactly one argument.
pub(crate) fn eval_factor(
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let [arg] = children else {
        return Ok(None);
    };
    let arg = super::evaluate_operands(arg, settings, None)?;
    Ok(Some(super::factor::factor(
        &arg,
        FactorAmount::Rational,
        &[],
        settings,
    )?))
}

/// `expand(u)`: `u` run through the expand operation itself — expanding with respect to all
/// variables — and its result expression as the value. `None` when the call does not have
/// exactly one argument.
pub(crate) fn eval_expand(
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let [arg] = children else {
        return Ok(None);
    };
    let arg = super::evaluate_operands(arg, settings, None)?;
    Ok(Some(super::expand::expand(&arg, &[], settings)?))
}
