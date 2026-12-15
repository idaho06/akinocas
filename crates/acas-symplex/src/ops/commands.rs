//! Evaluation of the command-valued expression forms `solve(eq, vars)`, `factor(u)` and
//! `expand(u)` inside an expression: the walk in [`super::lists`] hands them here with their
//! arguments already evaluated, and their value replaces the call.

use acas_engine::{EngineError, EngineOutput, EvalSettings, FactorAmount};
use acas_expr::{Expr, Head, Name};

use super::lists::{list_node, single_result};
use super::solve::is_vector;

/// Evaluates a `solve`, `factor` or `expand` call with the given name, node and already
/// evaluated children. A call whose arguments do not fit its form is returned unchanged.
pub(crate) fn eval(
    name: &str,
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    match name {
        "solve" => eval_solve(node, children, settings),
        "factor" => eval_command(node, children, settings, Command::Factor),
        "expand" => eval_command(node, children, settings, Command::Expand),
        _ => Ok(node.clone()),
    }
}

// ---------------------------------------------------------------- solve

/// `solve(eq, vars)`: the solutions of `eq` for its unknowns as one expression (see
/// [`solutions_node`]). `vars` is a single symbol or a vector of symbols; any other shape leaves
/// the call unchanged. The solve itself is the operation's own (see [`super::solve`]); a call
/// it refuses comes back as its error.
fn eval_solve(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [eq, vars] = children else {
        return Ok(node.clone());
    };
    let Some(unknowns) = unknowns_of(vars) else {
        return Ok(node.clone());
    };
    let output = super::solve::run(eq, &unknowns, settings)?;
    Ok(solutions_node(output.results))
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

/// Which command a `factor`/`expand` call runs.
enum Command {
    Factor,
    Expand,
}

/// `factor(u)` / `expand(u)`: `u` run through the operation itself — Rational factoring with
/// all variables, expanding with respect to all variables — and its one result expression as
/// the value.
fn eval_command(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
    command: Command,
) -> Result<Expr, EngineError> {
    let [arg] = children else {
        return Ok(node.clone());
    };
    let EngineOutput { results, .. } = match command {
        Command::Factor => super::factor::run(arg, FactorAmount::Rational, &[], settings)?,
        Command::Expand => super::expand::run(arg, &[], settings)?,
    };
    single_result(results)
}
