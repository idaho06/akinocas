//! The answer of an identity — a single equation whose simplified form is structurally zero:
//! the domain as interval pieces when a real condition applies, otherwise one entry naming
//! the excluded values, and `unknown = @1` when there are none.

use acas_engine::{Domain, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::build::{func, int, mul, node, sym};
use acas_expr::names::PIECEWISE_FUNCTION;
use acas_expr::{Expr, Head, substitute};
use symplex::assumptions::Assumption;

use crate::context::{declare_forced, new_context, to_ex};

use super::conditions::{
    self, Condition, Kind, condition_sets, intersect_all, zero_set_decided_empty,
};
use super::declared::{Declared, could_not_check_domain};
use super::inequality::{SetPieces, cut_pieces, pieces_answer, relation_context};
use super::simplify::joined_options;
use super::solve::presented_entry;

/// The answer of an identity — an equation whose simplified form is structurally zero: the
/// values of the unknown where the typed equation holds, read off its conditions (see
/// [`super::conditions`]). A real condition applies only when the request declares the
/// unknown real or narrower, a defined one always. When a real condition applies, the answer is the domain as
/// interval pieces, like an inequality's (see [`super::inequality`]): the intersection of
/// every applicable condition set, with the warning when one cannot be listed. Otherwise the
/// answer names the excluded values (see [`identity_exclusions`]), and with nothing left to
/// exclude, every value: `unknown = @1`. A condition on parameters alone is named in a warning.
pub(crate) fn identity_answer(
    expr: &Expr,
    unknown: &str,
    settings: &EvalSettings,
) -> EngineResponse {
    let values = identity_values(expr, unknown, settings);
    conditions::with_parameter_conditions(values, expr, unknown, settings)
}

/// The values of [`identity_answer`], read off the conditions that hold the unknown.
fn identity_values(expr: &Expr, unknown: &str, settings: &EvalSettings) -> EngineResponse {
    let declaration = Declared::of(settings, unknown);
    let collected = conditions::of(expr);
    let (defined, real): (Vec<&Condition>, Vec<&Condition>) = collected
        .iter()
        .filter(|condition| condition.mentions(unknown))
        .partition(|condition| condition.kind == Kind::NonZero);
    // Real conditions apply only to an unknown declared real or narrower.
    let mut warning = None;
    if declaration.is_some() && !real.is_empty() {
        let ctx = relation_context(expr, unknown, settings)?;
        let var = ctx.symbol(unknown);
        let (sets, set_warning) =
            condition_sets(real.iter().chain(&defined).copied(), &ctx, &var, unknown)?;
        let set = intersect_all(ctx.reals(), &sets);
        if let SetPieces::Pieces(pieces, range_warning) =
            cut_pieces(&set, declaration.as_ref(), &ctx)
        {
            let warning = joined_options([range_warning, set_warning]);
            return pieces_answer(unknown, &pieces, warning, &ctx);
        }
        // The domain gives no pieces: answer the exclusions with the domain warning.
        warning = Some(could_not_check_domain());
    }
    identity_exclusions(unknown, settings, &defined, warning)
}

/// The exclusions answer of an identity (see [`identity_answer`]): one entry
/// `unknown = piecewise(@1, D /= 0)`, `D` the excluded arguments multiplied in collection
/// order, each with the unknown replaced by `@1` — arguments that can never vanish
/// dropped (see [`never_vanishes`]) — or `unknown = @1` when nothing is left.
/// `warning` rides along.
fn identity_exclusions(
    unknown: &str,
    settings: &EvalSettings,
    defined: &[&Condition],
    warning: Option<String>,
) -> EngineResponse {
    let constant = sym("@1");
    let factors: Vec<Expr> = defined
        .iter()
        .filter(|condition| !never_vanishes(&condition.argument, unknown, settings))
        .map(|condition| substitute(&condition.argument, &[(sym(unknown), constant.clone())]))
        .collect();
    let value = if factors.is_empty() {
        constant
    } else {
        let excluded = match factors.as_slice() {
            [only] => only.clone(),
            _ => mul(factors),
        };
        let condition = node(Head::Ne, vec![excluded, int(0)]);
        func(PIECEWISE_FUNCTION, vec![constant, condition])
    };
    Ok(EngineOutput {
        results: vec![presented_entry(unknown, value)],
        note: None,
        warning,
    })
}

/// Whether the exclusion `argument /= 0` can never vanish, so it drops out of an identity's
/// answer: in the real domain, an argument whose zero set over the reals is decided empty,
/// such as `x^2 + 1`. An argument that cannot be decided — `tan(x)`, `cos(x)`, one that does
/// not convert — stays, and so does every argument outside the real domain.
fn never_vanishes(argument: &Expr, unknown: &str, settings: &EvalSettings) -> bool {
    if settings.domain != Domain::Real {
        return false;
    }
    let ctx = new_context();
    if declare_forced(&ctx, argument, settings, unknown, &[Assumption::Real]).is_err() {
        return false;
    }
    let Ok(argument_ex) = to_ex(&ctx, argument) else {
        return false;
    };
    zero_set_decided_empty(&ctx, &argument_ex, &ctx.symbol(unknown), Domain::Real)
}
