//! Expand.

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::{mul, pow};
use acas_expr::{Expr, Head, Name};
use num_bigint::Sign;
use symplex::prelude::Ex;

use crate::context::{declared_context, free_names, from_ex, single_var, to_ex};
use crate::{from_tree, present};

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Expand)]
}

/// Expands `expr` with respect to `vars` (empty means all). `vars` never limits the expansion
/// (symplex has no "expand with respect to" call); it only chooses the variable of partial
/// fractions. A relation is expanded side by side, keeping the head the user typed. A node
/// holding a `piecewise` with an undefined condition or a list where a scalar is expected is
/// mapped past the shared guard (see [`super::piecewise::map_unevaluable_flattened`]).
pub(crate) fn expand(
    expr: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    super::per_side(expr, |e| {
        super::piecewise::map_unevaluable_flattened(e, settings, &|part| {
            expand_one(part, vars, settings)
        })
    })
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
/// declared (see [`declared_context`]): the rectangular form of complex powers, quotients
/// and `abs` (see [`super::complex::rectangular`]), then the expression converted (see [`to_ex`]), then
/// expanded (or decomposed into partial fractions),
/// converted back, with every power of a product distributed (and expanded again when that
/// rewrote anything), presented.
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
    let expanded = from_tree(&out.map_err(crate::context::math)?)?;
    // The engine leaves a large power of a product standing in a term; its factors' powers can
    // then fold and combine with other terms.
    let distributed = distribute_powers(&expanded);
    if distributed == expanded {
        return Ok(present(expanded));
    }
    let ex = to_ex(&ctx, &distributed)?.expand();
    Ok(present(from_ex(&ex)?))
}

/// Writes every positive integer power of a product as the product of the powers,
/// `(a*b)^n` → `a^n*b^n`, which holds for any factors.
fn distribute_powers(expr: &Expr) -> Expr {
    expr.map_bottom_up(|node| {
        if let Expr::Node(Head::Pow, children) = &node
            && let [Expr::Node(Head::Mul, factors), exp @ Expr::Int(n)] = children.as_slice()
            && n.sign() == Sign::Plus
        {
            return mul(factors
                .iter()
                .map(|factor| pow(factor.clone(), exp.clone()))
                .collect());
        }
        node
    })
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
