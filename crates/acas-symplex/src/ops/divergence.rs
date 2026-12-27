//! The signed-infinity analysis of a definite integral symplex proved divergent: each end of
//! the interval is classified locally, in a fresh context that declares the integration
//! variable positive or negative according to the side of 0 it lies on, never as an
//! `F(b) - F(a)` difference across the interval. A sign is taken only when the integrand there
//! is provably real and holds no imaginary unit; any computation that fails means undecided,
//! never an error.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{add, div, int, neg, sym};
use acas_expr::{Expr, Head};
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::{Ex, SetEx};

use super::student_warnings::{MAX_POLES, print_point};
use crate::context::{declare, declare_forced, free_names, from_ex, new_context, to_ex};
use crate::present::{
    contains_sym, holds_binder, infinity, is_special_constant, is_undefined_constant, product,
};

/// The warning of a proven divergence that names no point.
const PLAIN_WARNING: &str = "the integral diverges";

/// The most singular points the analysis cuts the interval at.
const MAX_SINGULAR: usize = 16;

/// The answer of [`classify`]: the signed infinity or the finished warning, and the points
/// where the integral diverges, so the constant-factor check words its own warning from the
/// list without parsing the text.
pub(crate) struct Divergence {
    /// The printed points where the integral diverges, in ascending order, at most [`MAX_POLES`];
    /// empty when the analysis names no point.
    points: Vec<String>,
    /// The signed infinity or the finished warning.
    pub(crate) outcome: Outcome,
}

/// The decided outcome of [`classify`].
pub(crate) enum Outcome {
    /// The integral is this signed infinity.
    Value(Expr),
    /// The integral stays unevaluated with this warning.
    Warning(String),
}

/// The plain divergence warning, which names no point.
fn plain_warning() -> Divergence {
    Divergence {
        points: Vec::new(),
        outcome: Outcome::Warning(PLAIN_WARNING.to_owned()),
    }
}

/// The divergence analysis of the definite integral of `body` in `var_name` from `lo` to
/// `hi`, which symplex proved divergent. Returns the signed infinity when every end of the
/// interval allows one — negated when the bounds are reversed — and the warning otherwise; both
/// carry the printed points where the integral diverges, empty when no point is named. A bound
/// with a free name, a bound or singular point that is not a number, and a singular set that is
/// unevaluated, not finite or too large give the plain warning; the conversion errors of the
/// request propagate.
pub(crate) fn classify(
    body: &Expr,
    var_name: &str,
    lo: &Expr,
    hi: &Expr,
    settings: &EvalSettings,
) -> Result<Divergence, EngineError> {
    if !free_names(lo).is_empty() || !free_names(hi).is_empty() {
        return Ok(plain_warning());
    }
    let ctx = new_context();
    declare(&ctx, body, settings)?;
    declare(&ctx, lo, settings)?;
    declare(&ctx, hi, settings)?;
    let lo_ex = to_ex(&ctx, lo)?;
    let hi_ex = to_ex(&ctx, hi)?;
    let (Some(lo_bound), Some(hi_bound)) = (bound(&lo_ex), bound(&hi_ex)) else {
        return Ok(plain_warning());
    };
    let order = lo_bound
        .value()
        .partial_cmp(&hi_bound.value())
        .unwrap_or(Ordering::Equal);
    if order == Ordering::Equal {
        return Ok(plain_warning());
    }
    // Reversed bounds swap and negate the value.
    let swapped = order == Ordering::Greater;
    let (lo_bound, hi_bound, lo_ex, hi_ex, lo, hi) = if swapped {
        (hi_bound, lo_bound, hi_ex, lo_ex, hi, lo)
    } else {
        (lo_bound, hi_bound, lo_ex, hi_ex, lo, hi)
    };
    let mut cuts = vec![
        Cut::of_bound(lo_bound, lo_ex.clone(), lo.clone()),
        Cut::of_bound(hi_bound, hi_ex.clone(), hi.clone()),
    ];
    // 0 cuts the interval when it lies inside.
    if lo_bound.value() < 0.0 && 0.0 < hi_bound.value() {
        cuts.push(Cut::of_point(0.0, ctx.int(0), int(0)));
    }
    // The singular points inside the open interval cut it too.
    let integrand = to_ex(&ctx, body)?;
    let var = ctx.symbol(var_name);
    let interval = ctx.interval(&lo_ex, &hi_ex, IntervalKind::Open);
    let Some(points) = singular_points(&integrand, &var, &interval) else {
        return Ok(plain_warning());
    };
    for point in points {
        let (Ok(typed), Ok(value)) = (from_ex(&point), point.eval_f64()) else {
            return Ok(plain_warning());
        };
        if !value.is_finite() || value <= lo_bound.value() || hi_bound.value() <= value {
            continue;
        }
        cuts.push(Cut::of_point(value, point, typed));
    }
    cuts.sort_by(|a, b| a.value().partial_cmp(&b.value()).unwrap_or(Ordering::Equal));
    cuts.dedup_by(|a, b| a.value() == b.value());
    // Every segment between neighbouring cuts splits at an inner point, so each half has
    // exactly one cut end to classify.
    let mut ends: Vec<(usize, CutEnd)> = Vec::new();
    for index in 0..cuts.len() - 1 {
        let a = &cuts[index];
        let b = &cuts[index + 1];
        let (inner_typed, inner_value) = inner_point(a, b);
        if !(a.value() < inner_value && inner_value < b.value()) {
            // A split point that rounding pushed onto an end classifies nothing.
            ends.push((index, CutEnd::Undecided));
            ends.push((index + 1, CutEnd::Undecided));
            continue;
        }
        let inner = Endpoint {
            typed: inner_typed,
            value: inner_value,
        };
        let left = Half {
            upper: false,
            inner: inner.clone(),
        };
        let right = Half { upper: true, inner };
        ends.push((index, classify_end(body, var_name, settings, a, &left)?));
        ends.push((
            index + 1,
            classify_end(body, var_name, settings, b, &right)?,
        ));
    }
    // Combine the ends.
    let mut positive = false;
    let mut negative = false;
    let mut undecided = false;
    let mut named: BTreeSet<usize> = BTreeSet::new();
    for (cut, end) in &ends {
        match end {
            CutEnd::Finite => {}
            CutEnd::PosInf => {
                positive = true;
                named.insert(*cut);
            }
            CutEnd::NegInf => {
                negative = true;
                named.insert(*cut);
            }
            CutEnd::Undecided => {
                undecided = true;
                named.insert(*cut);
            }
        }
    }
    // The named cuts, ascending, at most MAX_POLES.
    let points: Vec<String> = named
        .iter()
        .filter_map(|&index| print_cut(&cuts[index]))
        .take(MAX_POLES)
        .collect();
    let joined = points.join(", ");
    if positive && negative {
        let warning = if points.is_empty() {
            PLAIN_WARNING.to_owned()
        } else {
            format!("the integral diverges at {var_name} = {joined} (inf - inf)")
        };
        return Ok(Divergence {
            points,
            outcome: Outcome::Warning(warning),
        });
    }
    if (positive || negative) && !undecided {
        // The value is that infinity, negated when the bounds were swapped.
        let positive = positive != swapped;
        return Ok(Divergence {
            points,
            outcome: Outcome::Value(if positive {
                sym("inf")
            } else {
                neg(sym("inf"))
            }),
        });
    }
    let warning = if points.is_empty() {
        PLAIN_WARNING.to_owned()
    } else {
        format!("the integral diverges at {var_name} = {joined}")
    };
    Ok(Divergence {
        points,
        outcome: Outcome::Warning(warning),
    })
}

/// The singular points of `integrand` in `var` inside `interval`, when symplex lists them as a
/// decided finite set of at most [`MAX_SINGULAR`]. `None` when the listing fails, is
/// unevaluated, is not a finite set, or is too large — any of those leaves the analysis
/// undecided, so the caller gives the plain warning.
fn singular_points(integrand: &Ex, var: &Ex, interval: &SetEx) -> Option<Vec<Ex>> {
    let singular = integrand.singularities(var, Some(interval)).ok()?;
    if singular.has_unevaluated() {
        return None;
    }
    let points = singular.as_finite_set()?;
    (points.len() <= MAX_SINGULAR).then_some(points)
}

/// An integrand prepared for another integration attempt — the retry of `eval_integral` and the
/// divergence re-check of [`proven_divergent`]: `ex` simplified by symplex in the same context.
/// `simplify()` normalizes the arithmetic, and the powers are denested because `simplify()`'s
/// size heuristic keeps a quotient like `1/x^(t + 1)` — which arrives as `(x^(t + 1))^(-1)` —
/// nested, while the integrator only recognizes the power form `x^(-t - 1)`.
pub(crate) fn simplified_integrand(ex: &Ex) -> Ex {
    ex.simplify().powdenest(false)
}

/// Whether symplex proves the definite integral of `integrand` in `sym` from `lo` to `hi`
/// divergent: the raw integrand or its simplified form (see [`simplified_integrand`]) refused
/// with `SymplexError::Divergent`. This is the divergence check of `eval_integral`, run on the
/// whole integrand and on the rest left after the constant factors are taken out.
pub(crate) fn proven_divergent(integrand: &Ex, sym: &Ex, lo: &Ex, hi: &Ex) -> bool {
    matches!(
        integrand.try_integrate_definite(sym, lo, hi),
        Err(SymplexError::Divergent { .. })
    ) || matches!(
        simplified_integrand(integrand).try_integrate_definite(sym, lo, hi),
        Err(SymplexError::Divergent { .. })
    )
}

/// The constant-factor divergence check of `eval_integral`: when the bounds have no free names
/// and the body is a product or quotient with a variable-free factor that carries a free name,
/// the rest left after taking those factors out is checked for divergence (see
/// [`proven_divergent`]); when it diverges, the whole integral diverges unless the factor is
/// zero, and the integral stays unevaluated with a warning naming the points [`classify`]
/// found (see [`constant_factor_warning`]). `Ok(None)` when the check does not apply — a bound
/// with a free name, any other body, a rest that does not convert, or a rest symplex does not
/// prove divergent. The conversions run in the caller's context; `classify`'s errors propagate.
pub(crate) fn constant_factor_divergence(
    body: &Expr,
    var_name: &str,
    lo: &Expr,
    hi: &Expr,
    settings: &EvalSettings,
    ctx: &Context,
    sym: &Ex,
) -> Result<Option<String>, EngineError> {
    if !free_names(lo).is_empty() || !free_names(hi).is_empty() {
        return Ok(None);
    }
    let Some(rest) = constant_factor_rest(body, var_name) else {
        return Ok(None);
    };
    let Ok(rest_ex) = to_ex(ctx, &rest) else {
        return Ok(None);
    };
    // The bounds convert here in the caller's context — the same conversion the caller's setup
    // already ran on them, so it cannot fail where that one succeeded.
    let lo_ex = to_ex(ctx, lo)?;
    let hi_ex = to_ex(ctx, hi)?;
    if !proven_divergent(&rest_ex, sym, &lo_ex, &hi_ex) {
        return Ok(None);
    }
    let divergence = classify(&rest, var_name, lo, hi, settings)?;
    Ok(Some(constant_factor_warning(var_name, &divergence.points)))
}

/// The integrand that remains when the variable-free factors of `body` are taken out, for the
/// constant-factor divergence check. `Some` only when `body` is a product or quotient — a `Neg`
/// wrapper stripped, a quotient written as a `Div` node or as a `Mul` node with a negative-power
/// factor — and at least one factor does not mention `var` but has a free name: a parameter
/// symplex cannot sign hides the divergence of the whole integrand, while the rest is numeric
/// enough to prove. The rest is the product of the factors that mention `var`, each on its own
/// side of the quotient, and `1` when no factor mentions `var`. `None` for any other body.
fn constant_factor_rest(body: &Expr, var: &str) -> Option<Expr> {
    let mut core = body;
    while let Expr::Node(Head::Neg, children) = core {
        let [inner] = children.as_slice() else {
            break;
        };
        core = inner;
    }
    if !matches!(core, Expr::Node(Head::Mul | Head::Div, _)) {
        return None;
    }
    let mut factors = Vec::new();
    collect_factors(body, true, &mut factors);
    // At least one variable-free factor must carry a free name: with only numeric constant
    // factors the integrand stays numeric enough for symplex's own divergence check.
    if !factors
        .iter()
        .any(|(_, factor)| !contains_sym(factor, var) && !free_names(factor).is_empty())
    {
        return None;
    }
    let mut rest_num = Vec::new();
    let mut rest_den = Vec::new();
    for (upper, factor) in factors {
        if contains_sym(&factor, var) {
            if upper {
                rest_num.push(factor);
            } else {
                rest_den.push(factor);
            }
        }
    }
    // `collect_factors` never yields a `Mul` factor, so `product`'s flattening changes nothing
    // here.
    Some(match (rest_num.is_empty(), rest_den.is_empty()) {
        (true, true) => int(1),
        (false, true) => product(rest_num),
        (true, false) => div(int(1), product(rest_den)),
        (false, false) => div(product(rest_num), product(rest_den)),
    })
}

/// The factors of a product or quotient `expr` with the side each sits on (`true` for the
/// numerator): a `Mul` flattens into its factors, a `Div` moves its denominator to the other
/// side, and a `Neg` wrapper contributes a `-1` factor on its own side — so the numerator
/// factors over the denominator factors multiply back to `expr`. Any other node, a negative
/// power included, is one factor.
fn collect_factors(expr: &Expr, upper: bool, factors: &mut Vec<(bool, Expr)>) {
    match expr {
        Expr::Node(Head::Mul, children) => {
            for child in children {
                collect_factors(child, upper, factors);
            }
        }
        Expr::Node(Head::Div, children) => {
            if let [numerator, denominator] = children.as_slice() {
                collect_factors(numerator, upper, factors);
                collect_factors(denominator, !upper, factors);
            } else {
                factors.push((upper, expr.clone()));
            }
        }
        Expr::Node(Head::Neg, children) => {
            if let [inner] = children.as_slice() {
                factors.push((upper, neg(int(1))));
                collect_factors(inner, upper, factors);
            } else {
                factors.push((upper, expr.clone()));
            }
        }
        _ => factors.push((upper, expr.clone())),
    }
}

/// The warning that the integral diverges for a nonzero constant factor: with the variable-free
/// factors taken out the rest diverges, so the whole integral diverges unless the factor is
/// zero. Names the points [`classify`] found, and no point when it found none.
fn constant_factor_warning(var_name: &str, points: &[String]) -> String {
    if points.is_empty() {
        "the integral diverges for a nonzero constant factor".to_owned()
    } else {
        format!(
            "the integral diverges at {var_name} = {} for a nonzero constant factor",
            points.join(", ")
        )
    }
}

/// A bound as an extended value: `-inf`, a finite number, or `inf`.
#[derive(Clone, Copy)]
enum Bound {
    NegInf,
    Finite(f64),
    PosInf,
}

impl Bound {
    /// The value for ordering: the f64 infinities for the infinite bounds.
    fn value(self) -> f64 {
        match self {
            Bound::NegInf => f64::NEG_INFINITY,
            Bound::Finite(value) => value,
            Bound::PosInf => f64::INFINITY,
        }
    }

    /// The sign of an infinite bound, `None` for a finite one.
    fn infinite(self) -> Option<Sign> {
        match self {
            Bound::NegInf => Some(Sign::Minus),
            Bound::Finite(_) => None,
            Bound::PosInf => Some(Sign::Plus),
        }
    }
}

/// The bound `ex` as an extended value: `None` for anything that is neither an infinity nor
/// a finite number (a `zoo`, a `nan`, an unevaluated form).
fn bound(ex: &Ex) -> Option<Bound> {
    match infinity(&from_ex(ex).ok()?) {
        Some(Sign::Minus) => Some(Bound::NegInf),
        Some(Sign::Plus) => Some(Bound::PosInf),
        _ => match ex.eval_f64() {
            Ok(value) if value.is_finite() => Some(Bound::Finite(value)),
            _ => None,
        },
    }
}

/// A cut point of the interval.
struct Cut {
    /// The point as an extended value, for ordering and the infinite sign.
    bound: Bound,
    /// The point in the analysis context, for printing.
    ex: Ex,
    /// The point as a typed expression, for conversion into the half contexts.
    typed: Expr,
}

impl Cut {
    /// The cut of a bound.
    fn of_bound(bound: Bound, ex: Ex, typed: Expr) -> Self {
        Self { bound, ex, typed }
    }

    /// The cut of a finite point.
    fn of_point(value: f64, ex: Ex, typed: Expr) -> Self {
        Self {
            bound: Bound::Finite(value),
            ex,
            typed,
        }
    }

    /// The numeric value, for ordering: the f64 infinities for the infinite ends.
    fn value(&self) -> f64 {
        self.bound.value()
    }

    /// The sign of an infinite end, `None` for a finite point.
    fn infinite(&self) -> Option<Sign> {
        self.bound.infinite()
    }
}

/// The inner end of a half: the point its segment splits at, as a typed expression and its
/// numeric value.
#[derive(Clone)]
struct Endpoint {
    /// The end as a typed expression, for conversion into the half's context.
    typed: Expr,
    /// The end's numeric value.
    value: f64,
}

/// One half of a segment between neighbouring cuts: the inner split point, and whether the cut
/// end is the half's upper end — the cut end is the half's other end.
struct Half {
    /// Whether the cut end is the half's upper end.
    upper: bool,
    /// The half's inner end.
    inner: Endpoint,
}

/// The inner point a segment splits at, as a typed expression and a value: the midpoint of
/// two finite ends, 0 for `(-inf, inf)`, `a + 1` for `(a, inf)` and `b - 1` for `(-inf, b)`.
fn inner_point(a: &Cut, b: &Cut) -> (Expr, f64) {
    match (a.infinite(), b.infinite()) {
        (Some(Sign::Minus), Some(Sign::Plus)) => (int(0), 0.0),
        (None, Some(Sign::Plus)) => (add(vec![a.typed.clone(), int(1)]), a.value() + 1.0),
        (Some(Sign::Minus), None) => (add(vec![b.typed.clone(), neg(int(1))]), b.value() - 1.0),
        _ => (
            div(add(vec![a.typed.clone(), b.typed.clone()]), int(2)),
            (a.value() + b.value()) / 2.0,
        ),
    }
}

/// The classification of one half's cut end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CutEnd {
    /// The integral over the half is finite at this end.
    Finite,
    /// The integral over the half diverges to `+inf` at this end.
    PosInf,
    /// The integral over the half diverges to `-inf` at this end.
    NegInf,
    /// The end allows no decision.
    Undecided,
}

/// The classification of the cut end of `half` — finite, `+inf`, `-inf` or undecided — decided
/// locally in a fresh context that declares the integration variable positive or negative
/// according to the side of 0 the half lies on, never as an `F(b) - F(a)` difference across the
/// interval. A sign is taken only when the integrand there is provably real and holds no
/// imaginary unit; any computation that fails means undecided, never an error.
fn classify_end(
    body: &Expr,
    var_name: &str,
    settings: &EvalSettings,
    cut: &Cut,
    half: &Half,
) -> Result<CutEnd, EngineError> {
    // The half runs from the cut end to the inner point; the cut end is the lower end unless
    // it is the upper one.
    let (lo_value, hi_value) = if half.upper {
        (half.inner.value, cut.value())
    } else {
        (cut.value(), half.inner.value)
    };
    let assumption = if lo_value >= 0.0 {
        Some(Assumption::Positive)
    } else if hi_value <= 0.0 {
        Some(Assumption::Negative)
    } else {
        None
    };
    let ctx = new_context();
    match assumption {
        Some(assumption) => declare_forced(&ctx, body, settings, var_name, &[assumption])?,
        None => declare(&ctx, body, settings)?,
    }
    let integrand = to_ex(&ctx, body)?;
    let var = ctx.symbol(var_name);
    let end = to_ex(&ctx, &cut.typed)?;
    let inner = to_ex(&ctx, &half.inner.typed)?;
    let (lo, hi) = if half.upper {
        (inner, end.clone())
    } else {
        (end.clone(), inner)
    };
    // A sign is taken only for a provably real integrand without the imaginary unit.
    let sign_allowed = assumption.is_some()
        && integrand.is_real() == Some(true)
        && from_ex(&integrand).is_ok_and(|expr| !contains_sym(&expr, "i"));
    let infinite_end = cut.infinite().is_some();
    // A finite end where the integrand has a finite one-sided limit is finite.
    if !infinite_end && is_finite(&one_sided(&integrand, &var, &end, half.upper)) {
        return Ok(CutEnd::Finite);
    }
    // Otherwise the one-sided limit of the antiderivative decides.
    let antiderivative = integrand.integrate(&var);
    let limit = if infinite_end {
        antiderivative.limit(&var, &end)
    } else {
        one_sided(&antiderivative, &var, &end, half.upper)
    };
    if !is_unevaluated(&antiderivative) && !is_unevaluated(&limit) {
        if is_finite(&limit) {
            return Ok(CutEnd::Finite);
        }
        let Some(sign) = infinite_sign(&limit) else {
            return Ok(CutEnd::Undecided);
        };
        if !sign_allowed {
            return Ok(CutEnd::Undecided);
        }
        // The half's integral is +F(end) at an upper end and -F(end) at a lower end.
        let sign = if half.upper { sign } else { opposite(sign) };
        return Ok(signed_end(sign));
    }
    // An unevaluated antiderivative or limit: the definite integral over the half decides.
    match integrand.try_integrate_definite(&var, &lo, &hi) {
        Ok(_) => Ok(CutEnd::Finite),
        Err(SymplexError::Divergent { .. }) => {
            let limit = if infinite_end {
                integrand.limit(&var, &end)
            } else {
                one_sided(&integrand, &var, &end, half.upper)
            };
            match limit_sign(&limit, infinite_end) {
                // Here the sign is the sign of the integrand, with no negation for a lower end.
                Some(sign) if sign_allowed => Ok(signed_end(sign)),
                _ => Ok(CutEnd::Undecided),
            }
        }
        Err(_) => Ok(CutEnd::Undecided),
    }
}

/// The one-sided limit at a finite end: `limit_left` at an upper end, `limit_right` at a
/// lower one.
fn one_sided(f: &Ex, var: &Ex, end: &Ex, upper: bool) -> Ex {
    if upper {
        f.limit_left(var, end)
    } else {
        f.limit_right(var, end)
    }
}

/// The sign of `ex` when it is exactly `inf` or `-inf`.
fn infinite_sign(ex: &Ex) -> Option<Sign> {
    infinity(&from_ex(ex).ok()?)
}

/// Whether the converted `ex` is a finite value: no `inf`, `zoo` or `nan` leaf and no
/// leftover binder node.
fn is_finite(ex: &Ex) -> bool {
    let Ok(expr) = from_ex(ex) else {
        return false;
    };
    !expr.any(is_special_constant) && !holds_binder(&expr)
}

/// Whether the converted `ex` is unevaluated: a leftover binder node or a `zoo`/`nan` leaf.
fn is_unevaluated(ex: &Ex) -> bool {
    let Ok(expr) = from_ex(ex) else {
        return true;
    };
    holds_binder(&expr) || expr.any(is_undefined_constant)
}

/// The sign a limit gives when the antiderivative is unevaluated: an exact infinity, and at
/// an infinite end also a nonzero finite value.
fn limit_sign(limit: &Ex, infinite_end: bool) -> Option<Sign> {
    if let Some(sign) = infinite_sign(limit) {
        return Some(sign);
    }
    if infinite_end
        && is_finite(limit)
        && let Ok(value) = limit.eval_f64()
        && value != 0.0
    {
        return Some(if value > 0.0 { Sign::Plus } else { Sign::Minus });
    }
    None
}

fn signed_end(sign: Sign) -> CutEnd {
    if sign == Sign::Plus {
        CutEnd::PosInf
    } else {
        CutEnd::NegInf
    }
}

fn opposite(sign: Sign) -> Sign {
    match sign {
        Sign::Plus => Sign::Minus,
        _ => Sign::Plus,
    }
}

/// The printed form of a cut for the warning: `-inf` / `inf` for an infinite end, the
/// canonical point otherwise (see [`print_point`]).
fn print_cut(cut: &Cut) -> Option<String> {
    match cut.infinite() {
        Some(Sign::Minus) => Some("-inf".to_owned()),
        Some(Sign::Plus) => Some("inf".to_owned()),
        _ => print_point(&cut.ex),
    }
}
