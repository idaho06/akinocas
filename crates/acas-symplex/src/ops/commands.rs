//! Evaluation of the command-valued expression forms `solve(eq, vars)`, `factor(u)` and
//! `expand(u)` inside an expression: the walk in [`super::lists`] hands them here with their
//! arguments already evaluated, and their value replaces the call. Each evaluator returns
//! `None` — the call stays unchanged — when its arguments do not have its form.

use acas_engine::{EngineError, EvalSettings, FactorAmount};
use acas_expr::{Expr, Head, Name};
use acas_i18n::Text;

use super::lists::{Remarks, SolveWarning, list_node};
use super::solve::SolveFindings;
use super::solve::{NO_SOLUTIONS_NOTE, is_vector};

// ---------------------------------------------------------------- solve

/// `solve(eq, vars)`: the solutions of `eq` for its unknowns as one expression (see
/// [`solutions_node`]). `vars` is a single symbol or a vector of symbols; any other shape
/// leaves the call unchanged. The solve itself is the operation's own (see [`super::solve`]);
/// a call it refuses comes back as its error. The solve's warning, note and parameter warning
/// are pushed to `remarks` — the parameter warning structured, for the engine to format like a
/// top-level solve's own. `bound` holds the variables the enclosing binders and generators
/// bind: a parameter warning naming one of them says nothing, since that variable takes each
/// value the binder runs through rather than a general one.
pub(crate) fn eval_solve(
    children: &[Expr],
    settings: &EvalSettings,
    bound: &[Name],
    remarks: &mut Remarks,
) -> Result<Option<Expr>, EngineError> {
    let [eq, vars] = children else {
        return Ok(None);
    };
    let Some(unknowns) = unknowns_of(vars) else {
        return Ok(None);
    };
    // The refusal reads the equation as written: evaluating its operands replaces a
    // call such as `rank` by its value for general parameters.
    super::solve::refuse_unknown_inside_generic_call(eq, &unknowns)?;
    let evaluated = super::evaluate_operands(eq, &unknowns, settings, true, &mut remarks.warnings)?;
    super::solve::refuse_absent_unknown(eq, &evaluated, &unknowns)?;
    let mut findings = SolveFindings::default();
    let output =
        super::solve::run_with_analysis(&evaluated, eq, &unknowns, settings, &mut findings)?;
    remarks.holds_where.extend(findings.holds_where);
    // The parameter warning of the solve, structured for the engine to format. A parameter
    // bound around the call takes each value the binder runs through rather than a general
    // one, so it is left unsaid.
    if let Some(analysis) = findings.system
        && !analysis
            .input
            .parameters
            .iter()
            .any(|parameter| bound.iter().any(|name| name.as_str() == parameter))
        && let Some(warning) =
            super::special_values::solve_warning(&analysis, &output.results, settings)
    {
        remarks.solve_warnings.push(SolveWarning {
            warning,
            had_results: !output.results.is_empty(),
        });
    }
    if let Some(warning) = output.warning {
        remarks.warnings.push(warning);
    }
    // The empty list already says that there is no solution.
    if let Some(note) = output.note.filter(|note| *note != NO_SOLUTIONS_NOTE) {
        remarks.notes.push(note);
    }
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
    warnings: &mut Vec<Text>,
) -> Result<Option<Expr>, EngineError> {
    let [arg] = children else {
        return Ok(None);
    };
    let arg = super::evaluate_operands(arg, &[], settings, false, warnings)?;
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
    warnings: &mut Vec<Text>,
) -> Result<Option<Expr>, EngineError> {
    let [arg] = children else {
        return Ok(None);
    };
    let arg = super::evaluate_operands(arg, &[], settings, false, warnings)?;
    Ok(Some(super::expand::expand(&arg, &[], settings)?))
}
