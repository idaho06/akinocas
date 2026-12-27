//! Warnings for answers a reader may not expect: a result that is unbounded or
//! undefined though the expression as asked is neither, a definite integral left
//! unevaluated over a point where its integrand is not defined, and a principal
//! root where a real one exists. No computation here fails the operation: any
//! error gives no warning.

use acas_engine::{Domain, EvalSettings, SPECIAL_VALUE_WARNINGS};
use acas_expr::{Expr, print_canonical};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use super::simplify::{numeric_root, real_value};
use crate::context::from_ex;
use crate::present::{contains_sym, present};

/// The most points a warning names; symplex lists them in ascending order.
pub(crate) const MAX_POLES: usize = 3;

/// The form a point takes in a warning.
pub(crate) fn print_point(point: &Ex) -> Option<String> {
    Some(print_canonical(&present(from_ex(point).ok()?)))
}

/// The unbounded/undefined warnings for `results` that hold a special constant the
/// expression as asked does not hold.
pub(crate) fn special_value_warnings(asked: &Expr, results: &[Expr]) -> Vec<String> {
    SPECIAL_VALUE_WARNINGS
        .into_iter()
        .filter(|(name, _)| {
            !contains_sym(asked, name) && results.iter().any(|r| contains_sym(r, name))
        })
        .map(|(_, warning)| warning.to_owned())
        .collect()
}

/// The real-root warnings for every numeric odd root of a negative number in `asked`,
/// when the domain is not complex. The value named is the real value of the power (see
/// [`real_value`]); a root whose value does not compute gives no warning.
pub(crate) fn real_root_warnings(asked: &Expr, settings: &EvalSettings) -> Vec<String> {
    if settings.domain == Domain::Complex {
        return Vec::new();
    }
    let mut warnings = Vec::new();
    collect_real_roots(asked, &mut warnings);
    warnings
}

/// Walks `expr` pre-order, pushing the real-root warning of every numeric odd root of
/// a negative number into `warnings`.
fn collect_real_roots(expr: &Expr, warnings: &mut Vec<String>) {
    if let Some(exp) = numeric_root(expr)
        && exp.denom().bit(0)
        && let Ok(value) = real_value(expr, &exp)
    {
        let text = print_canonical(&present(value));
        warnings.push(format!(
            "the real root is {text}: use Simplify with Branch Real"
        ));
    }
    if let Expr::Node(_, children) = expr {
        for child in children {
            collect_real_roots(child, warnings);
        }
    }
}

/// The singular points of `integrand` in `var` inside `interval`, when symplex lists them as a
/// decided finite set; `None` when the listing fails, is unevaluated or is not finite.
pub(crate) fn singular_points(integrand: &Ex, var: &Ex, interval: &SetEx) -> Option<Vec<Ex>> {
    let singular = integrand.singularities(var, Some(interval)).ok()?;
    if singular.has_unevaluated() {
        return None;
    }
    singular.as_finite_set()
}

/// The pole warning for a definite integral left unevaluated: the points inside the
/// open interval `(lo, hi)` where the integrand is not defined, in ascending order.
/// `None` when the singularities do not compute, are empty, or are not a decided
/// finite set.
pub(crate) fn pole_warning(
    ctx: &Context,
    integrand: &Ex,
    var: &Ex,
    var_name: &str,
    lo: &Ex,
    hi: &Ex,
) -> Option<String> {
    let interval = ctx.interval(lo, hi, IntervalKind::Open);
    let points = singular_points(integrand, var, &interval)?;
    if points.is_empty() {
        return None;
    }
    let named: Vec<String> = points
        .iter()
        .take(MAX_POLES)
        .map(print_point)
        .collect::<Option<Vec<_>>>()?;
    Some(format!(
        "the integrand is not defined at {var_name} = {} inside the interval",
        named.join(", ")
    ))
}
