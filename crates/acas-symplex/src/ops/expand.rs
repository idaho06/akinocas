//! Expand (implementation-plan P4.11; derive-reference §2a, §2b check 1, §7).

use std::collections::BTreeSet;

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Name};
use symplex::prelude::Ex;

use crate::context::{declare, new_context, to_radians};
use crate::{from_tree, present, to_tree};

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Expand)]
}

/// Expands `expr` with respect to `vars` (empty means all). `vars` never limits the expansion
/// (symplex has no "expand with respect to" call); it only chooses the variable of partial
/// fractions. A relation is expanded side by side and keeps the head the user typed (S6 §1).
pub(crate) fn run(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    let result = super::per_side(expr, |e| expand_one(e, vars, settings))?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
    })
}

/// Expands one non-relation expression in a fresh symplex context (see [`new_context`]): the
/// free variables are declared and trig arguments are converted from degrees (P4.8), then
/// convert, expand (or decompose into partial fractions), convert back, present.
fn expand_one(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = new_context(settings);
    declare(&ctx, expr, settings)?;
    let tree = to_tree(&to_radians(expr, settings))?;
    let ex = ctx.from_tree(&tree);
    let out = match partial_fraction_var(expr, vars) {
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
        _ => {
            let free = free_names(expr);
            if free.len() == 1 {
                free.iter().next().copied()
            } else {
                None
            }
        }
    }
}

/// Whether `ex` is a rational function whose denominator is non-constant and depends on `var`.
/// A plain polynomial has a constant denominator and must go to `expand`, because
/// `partial_fractions` returns it unexpanded.
fn has_dependent_denominator(ex: &Ex, var: &Ex) -> bool {
    let (_, denominator) = ex.as_numer_denom();
    !denominator.is_constant() && denominator.contains(var)
}

/// The distinct names of every `Sym` leaf in `expr`, except the constants (the same rule as
/// the declaration pass in [`crate::context`]).
fn free_names(expr: &Expr) -> BTreeSet<&str> {
    fn collect<'a>(expr: &'a Expr, names: &mut BTreeSet<&'a str>) {
        match expr {
            Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) => {
                names.insert(name.as_str());
            }
            Expr::Node(_, children) => {
                for child in children {
                    collect(child, names);
                }
            }
            _ => {}
        }
    }
    let mut names = BTreeSet::new();
    collect(expr, &mut names);
    names
}
