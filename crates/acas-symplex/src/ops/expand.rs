//! Expand.

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::{Expr, Name};
use symplex::prelude::Ex;

use crate::context::{declared_context, free_names, single_var, to_ex};
use crate::present::flatten_groups;
use crate::{from_tree, present};

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Expand)]
}

/// Expands `expr` with respect to `vars` (empty means all). `vars` never limits the expansion
/// (symplex has no "expand with respect to" call); it only chooses the variable of partial
/// fractions. A relation is expanded side by side, keeping the head the user typed. A node
/// holding a `piecewise` with an undefined condition never reaches symplex, which would decide
/// that condition and drop its case: the shared guard maps past it (see
/// [`super::piecewise::map_held`]), and the rebuilt groups are flattened.
pub(crate) fn expand(
    expr: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    super::per_side(expr, |e| expand_guarded(e, vars, settings))
}

/// [`expand_one`] behind the shared guard: a part with nothing held expands whole; a held node
/// is mapped past, and the rebuilt groups are flattened (the guard rebuilds them nested, and
/// [`present`] would reorder terms the map placed in place — see
/// [`crate::present::flatten_groups`]).
fn expand_guarded(
    expr: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    if !super::piecewise::holds_undefined(expr, settings) {
        return expand_one(expr, vars, settings);
    }
    super::piecewise::map_held(expr, settings, &|e| expand_one(e, vars, settings))
        .map(flatten_groups)
}

/// An Expand request's output: [`expand`]'s one result, no note, no warning.
pub(crate) fn run(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expand(expr, vars, settings)?],
        note: None,
        warning: None,
    })
}

/// Expands one non-relation expression in a fresh symplex context with its free variables
/// declared (see [`declared_context`]): the rectangular form of complex quotients and of `abs`
/// (see [`super::complex::rectangular`]), then the expression converted (see [`to_ex`]), then
/// expanded (or decomposed into partial fractions),
/// converted back, presented.
fn expand_one(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> Result<Expr, EngineError> {
    let expr = super::complex::rectangular(expr, settings)?;
    let ctx = declared_context(&expr, settings)?;
    let ex = to_ex(&ctx, &expr)?;
    let out = match partial_fraction_var(&expr, vars) {
        Some(name) => {
            let var = ctx.symbol(name);
            if has_dependent_denominator(&ex, &var) {
                ex.partial_fractions(&var).to_tree()
            } else {
                ex.expand().to_tree()
            }
        }
        None => ex.expand().to_tree(),
    };
    let result = present(from_tree(&out)?);
    Ok(result)
}

/// The variable of the partial-fraction decomposition: the one name of `vars` when it has
/// exactly one, else the expression's only free variable, else none.
fn partial_fraction_var<'a>(expr: &'a Expr, vars: &'a [Name]) -> Option<&'a str> {
    match vars {
        [name] => Some(name.as_str()),
        _ => single_var(&free_names(expr)),
    }
}

/// Whether `ex` is a rational function whose denominator is non-constant and depends on `var`.
/// A plain polynomial has a constant denominator and must go to `expand`, because
/// `partial_fractions` returns it unexpanded.
fn has_dependent_denominator(ex: &Ex, var: &Ex) -> bool {
    let (_, denominator) = ex.as_numer_denom();
    !denominator.is_constant() && denominator.contains(var)
}
