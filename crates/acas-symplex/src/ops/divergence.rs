//! The signed-infinity analysis of a definite integral symplex proved divergent: each end of
//! the interval is classified locally, in a fresh context that declares the integration
//! variable positive or negative according to the side of 0 it lies on, never as an
//! `F(b) - F(a)` difference across the interval. A sign is taken only when the integrand there
//! is provably real and holds no imaginary unit; any computation that fails means undecided,
//! never an error. The integral itself is attempted on the raw integrand and, unless that gave
//! a value or proved divergence, on the simplified one (see [`attempt_definite`]), the single
//! attempt `eval_integral` and the constant-factor check both run.

use acas_i18n::Text;
use std::cmp::Ordering;
use std::collections::BTreeSet;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{add, div, int, neg, sym};
use acas_expr::{Expr, Head, parse_canonical, print_canonical};
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::errors::ErrorKind;
use symplex::expr::Ex;

use super::student_warnings::{MAX_POLES, print_point, singular_points};
use crate::context::{declare, declare_forced, from_ex, has_free_variable, new_context, to_ex};
use crate::present::{
    contains_sym, holds_binder, infinity, is_special_constant, is_undefined_constant, product,
};

/// The warning of a proven divergence that names no point.
pub(crate) const PLAIN_WARNING: &str = "the integral diverges";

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
    Warning(Text),
}

/// [`PLAIN_WARNING`] as a text.
fn plain() -> Text {
    Text::new("msg-engine-diverges", PLAIN_WARNING)
}

/// The plain divergence warning, which names no point.
fn plain_warning() -> Divergence {
    Divergence {
        points: Vec::new(),
        outcome: Outcome::Warning(plain()),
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
    if has_free_variable(lo) || has_free_variable(hi) {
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
    if lo_bound.value() == hi_bound.value() {
        return Ok(plain_warning());
    }
    // Reversed bounds swap and negate the value.
    let swapped = lo_bound.value() > hi_bound.value();
    let (lo_bound, hi_bound, lo_ex, hi_ex, lo, hi) = if swapped {
        (hi_bound, lo_bound, hi_ex, lo_ex, hi, lo)
    } else {
        (lo_bound, hi_bound, lo_ex, hi_ex, lo, hi)
    };
    let mut cuts = vec![
        Cut {
            bound: lo_bound,
            ex: lo_ex.clone(),
            typed: lo.clone(),
        },
        Cut {
            bound: hi_bound,
            ex: hi_ex.clone(),
            typed: hi.clone(),
        },
    ];
    // Each half lies on one side of 0, so the variable has a sign there.
    if lo_bound.value() < 0.0 && 0.0 < hi_bound.value() {
        cuts.push(Cut::of_point(0.0, ctx.int(0), int(0)));
    }
    // The singular points inside the open interval cut it too.
    let integrand = to_ex(&ctx, body)?;
    let var = ctx.symbol(var_name);
    let interval = ctx.interval(&lo_ex, &hi_ex, IntervalKind::Open);
    let Some(points) =
        singular_points(&integrand, &var, &interval).filter(|points| points.len() <= MAX_SINGULAR)
    else {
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
    cuts.sort_by(|a, b| {
        a.bound
            .value()
            .partial_cmp(&b.bound.value())
            .unwrap_or(Ordering::Equal)
    });
    cuts.dedup_by(|a, b| a.bound.value() == b.bound.value());
    // Every segment between neighbouring cuts splits at an inner point, so each half has
    // exactly one cut end to classify.
    let mut ends: Vec<(usize, CutEnd)> = Vec::new();
    for index in 0..cuts.len() - 1 {
        let a = &cuts[index];
        let b = &cuts[index + 1];
        let (inner_typed, inner_value) = inner_point(a, b);
        if !(a.bound.value() < inner_value && inner_value < b.bound.value()) {
            // A split point that rounding pushed onto an end classifies nothing.
            ends.push((index, CutEnd::Undecided));
            ends.push((index + 1, CutEnd::Undecided));
            continue;
        }
        let left = Half {
            upper: false,
            typed: inner_typed,
            value: inner_value,
        };
        let right = Half {
            upper: true,
            ..left.clone()
        };
        ends.push((index, classify_end(body, var_name, settings, a, &left)?));
        ends.push((
            index + 1,
            classify_end(body, var_name, settings, b, &right)?,
        ));
    }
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
    let points: Vec<String> = named
        .iter()
        .filter_map(|&index| print_point(&cuts[index].ex))
        .take(MAX_POLES)
        .collect();
    let outcome = if positive && negative {
        // Without a named point the plain warning stands alone.
        Outcome::Warning(if points.is_empty() {
            diverges(var_name, &points)
        } else {
            let warning = diverges(var_name, &points);
            Text::new("msg-engine-inf-minus-inf", format!("{warning} (inf - inf)"))
                .arg("warning", warning)
        })
    } else if (positive || negative) && !undecided {
        // The value is that infinity, negated when the bounds were swapped.
        Outcome::Value(if positive != swapped {
            sym("inf")
        } else {
            neg(sym("inf"))
        })
    } else {
        Outcome::Warning(diverges(var_name, &points))
    };
    Ok(Divergence { points, outcome })
}

/// The warning that the integral diverges, naming `points` when there are any.
fn diverges(var_name: &str, points: &[String]) -> Text {
    if points.is_empty() {
        return plain();
    }
    let points = points.join(", ");
    Text::new(
        "msg-engine-diverges-at",
        format!("{PLAIN_WARNING} at {var_name} = {points}"),
    )
    .arg("name", var_name)
    .arg("points", points)
}

/// The warning for an expression whose numeric evaluation symplex proved divergent for
/// `reason`. `None` when the expression holds a sum or a product, or does not hold exactly one
/// integral, so that something else could be what diverges. Otherwise the warning names the
/// variable and the point the `reason` carries (see [`approached_point`]), and is the plain
/// warning when the reason carries no point.
pub(crate) fn proved_numerically(expr: &Expr, reason: &str) -> Option<Text> {
    let mut variables = Vec::new();
    if !only_integrals(expr, &mut variables) {
        return None;
    }
    let [variable] = variables.as_slice() else {
        return None;
    };
    let points: Vec<String> = approached_point(reason).into_iter().collect();
    Some(diverges(variable, &points))
}

/// Collects the integration variables of `expr`; `false` when it holds a sum or a product.
fn only_integrals<'a>(expr: &'a Expr, variables: &mut Vec<&'a str>) -> bool {
    let Expr::Node(head, children) = expr else {
        return true;
    };
    match (head, children.as_slice()) {
        (Head::Sum | Head::Product, _) => return false,
        (Head::Integral, [_, Expr::Sym(variable), ..]) => variables.push(variable.as_str()),
        _ => {}
    }
    children
        .iter()
        .all(|child| only_integrals(child, variables))
}

/// The point in symplex's "not integrable as x → 0⁺ (…)", without the side it is approached
/// from. The error carries the point in this text alone, which always calls the variable `x`;
/// any other text names no point.
fn approached_point(reason: &str) -> Option<String> {
    let (_, rest) = reason.split_once("not integrable as x → ")?;
    let (point, _) = rest.split_once(" (comparison")?;
    let point = point
        .trim_end_matches(['⁺', '⁻'])
        .replace('−', "-")
        .replace('∞', "inf");
    let point = parse_canonical(&point).ok()?;
    Some(print_canonical(&point))
}

/// An integrand prepared for a second integration attempt, which [`attempt_definite`] and the
/// indefinite retry of `eval_integral` both run: `ex` simplified by symplex in the same context.
/// `simplify()` normalizes the arithmetic, and the powers are denested because `simplify()`'s
/// size heuristic keeps a quotient like `1/x^(t + 1)` — which arrives as `(x^(t + 1))^(-1)` —
/// nested, while the integrator only recognizes the power form `x^(-t - 1)`.
pub(crate) fn simplified_integrand(ex: &Ex) -> Ex {
    ex.simplify().powdenest(false)
}

/// The outcome of [`attempt_definite`].
pub(crate) enum DefiniteOutcome {
    /// A form integrated to this value, which holds no binder.
    Value(Expr),
    /// A form proved the integral divergent.
    Divergent,
    /// Neither form gave a value or proved divergence.
    Refused,
}

/// The definite integral of `integrand` in `sym` from `lo` to `hi`, attempted on the raw
/// integrand and, unless that gave a value or proved divergence, on its simplified form (see
/// [`simplified_integrand`]) when that differs from the raw one. A form gives a value when
/// `try_integrate_definite` succeeds and the result converts to an expression holding no
/// binder, and proves divergence when it fails with `SymplexError::Divergent`; any other error
/// refuses the form. The binder check matters because a one-sided limit or a held sum or
/// product round-trips as an ordinary call, which `try_integrate_definite` does not refuse and
/// which converts back to a binder — a result still holding one is a refusal, not a value. The
/// raw form's value is kept even when the simplified form presents it differently. This is the
/// single integration attempt of `eval_integral`, run on the whole integrand, and of
/// [`constant_factor_divergence`], run on the rest left after the constant factors are taken
/// out.
pub(crate) fn attempt_definite(
    integrand: &Ex,
    sym: &Ex,
    lo: &Ex,
    hi: &Ex,
) -> Result<DefiniteOutcome, EngineError> {
    if let Some(outcome) = attempt_form(integrand, sym, lo, hi)? {
        return Ok(outcome);
    }
    let simplified = simplified_integrand(integrand);
    if simplified.id() != integrand.id()
        && let Some(outcome) = attempt_form(&simplified, sym, lo, hi)?
    {
        return Ok(outcome);
    }
    Ok(DefiniteOutcome::Refused)
}

/// One form's attempt in [`attempt_definite`]: the value or the divergence the form gave, or
/// `None` when the form is refused.
fn attempt_form(
    integrand: &Ex,
    sym: &Ex,
    lo: &Ex,
    hi: &Ex,
) -> Result<Option<DefiniteOutcome>, EngineError> {
    match integrand.try_integrate_definite(sym, lo, hi) {
        Ok(value) => {
            let expr = from_ex(&value)?;
            if holds_binder(&expr) {
                Ok(None)
            } else {
                Ok(Some(DefiniteOutcome::Value(expr)))
            }
        }
        Err(e) if e.kind() == ErrorKind::Divergent => Ok(Some(DefiniteOutcome::Divergent)),
        Err(_) => Ok(None),
    }
}

/// The constant-factor divergence check of `eval_integral`: when the bounds have no free names
/// and the body is a product or quotient with a variable-free factor that carries a free name,
/// the rest left after taking those factors out is checked for divergence (see
/// [`attempt_definite`]); when it diverges, the whole integral diverges unless the factor is
/// zero, and the integral stays unevaluated with a warning naming the points [`classify`]
/// found . `Ok(None)` when the check does not apply — a bound
/// with a free name, any other body, a rest that does not convert, or a rest symplex does not
/// prove divergent. The conversions run in the caller's context; the errors of the attempt and
/// of `classify` propagate.
pub(crate) fn constant_factor_divergence(
    body: &Expr,
    var_name: &str,
    (lo, hi): (&Expr, &Expr),
    (lo_ex, hi_ex): (&Ex, &Ex),
    settings: &EvalSettings,
    ctx: &Context,
    sym: &Ex,
) -> Result<Option<Text>, EngineError> {
    if has_free_variable(lo) || has_free_variable(hi) {
        return Ok(None);
    }
    let Some(rest) = constant_factor_rest(body, var_name) else {
        return Ok(None);
    };
    let Ok(rest_ex) = to_ex(ctx, &rest) else {
        return Ok(None);
    };
    if !matches!(
        attempt_definite(&rest_ex, sym, lo_ex, hi_ex)?,
        DefiniteOutcome::Divergent
    ) {
        return Ok(None);
    }
    let divergence = classify(&rest, var_name, lo, hi, settings)?;
    let warning = diverges(var_name, &divergence.points);
    let english = format!("{warning} for a nonzero constant factor");
    Ok(Some(
        Text::new("msg-engine-diverges-factor", english).arg("warning", warning),
    ))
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
        .any(|(_, factor)| !contains_sym(factor, var) && has_free_variable(factor))
    {
        return None;
    }
    let (num, den): (Vec<_>, Vec<_>) = factors
        .into_iter()
        .filter(|(_, factor)| contains_sym(factor, var))
        .partition(|(upper, _)| *upper);
    let [num, den] = [num, den].map(|side| side.into_iter().map(|(_, factor)| factor).collect());
    let den: Vec<Expr> = den;
    Some(if den.is_empty() {
        product(num)
    } else {
        div(product(num), product(den))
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
    /// The cut of a finite point.
    fn of_point(value: f64, ex: Ex, typed: Expr) -> Self {
        Self {
            bound: Bound::Finite(value),
            ex,
            typed,
        }
    }
}

/// One half of a segment between neighbouring cuts: the inner split point, and whether the cut
/// end — the half's other end — is the upper one.
#[derive(Clone)]
struct Half {
    /// Whether the cut end is the half's upper end.
    upper: bool,
    /// The inner end as a typed expression, for conversion into the half's context.
    typed: Expr,
    /// The inner end's numeric value.
    value: f64,
}

/// The inner point a segment splits at, as a typed expression and a value: the midpoint of
/// two finite ends, 0 for `(-inf, inf)`, `a + 1` for `(a, inf)` and `b - 1` for `(-inf, b)`.
fn inner_point(a: &Cut, b: &Cut) -> (Expr, f64) {
    match (a.bound.infinite(), b.bound.infinite()) {
        (Some(Sign::Minus), Some(Sign::Plus)) => (int(0), 0.0),
        (None, Some(Sign::Plus)) => (add(vec![a.typed.clone(), int(1)]), a.bound.value() + 1.0),
        (Some(Sign::Minus), None) => (
            add(vec![b.typed.clone(), neg(int(1))]),
            b.bound.value() - 1.0,
        ),
        _ => (
            div(add(vec![a.typed.clone(), b.typed.clone()]), int(2)),
            (a.bound.value() + b.bound.value()) / 2.0,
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

/// The classification of the cut end of `half` (see the module docs).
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
        (half.value, cut.bound.value())
    } else {
        (cut.bound.value(), half.value)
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
    let inner = to_ex(&ctx, &half.typed)?;
    let (lo, hi) = if half.upper {
        (inner, end.clone())
    } else {
        (end.clone(), inner)
    };
    let infinite_end = cut.bound.infinite().is_some();
    let end_limit = |f: &Ex| {
        if infinite_end {
            f.limit(&var, &end)
        } else {
            one_sided(f, &var, &end, half.upper)
        }
    };
    // A finite end where the integrand has a finite one-sided limit is finite.
    let integrand_limit = (!infinite_end).then(|| end_limit(&integrand));
    if integrand_limit.as_ref().is_some_and(is_finite) {
        return Ok(CutEnd::Finite);
    }
    // A sign is taken only for a provably real integrand without the imaginary unit.
    let sign_allowed = || {
        assumption.is_some()
            && integrand.is_real() == Some(true)
            && from_ex(&integrand).is_ok_and(|expr| !contains_sym(&expr, "i"))
    };
    // Otherwise the one-sided limit of the antiderivative decides.
    let antiderivative = integrand.integrate(&var);
    if !is_unevaluated(&antiderivative) {
        let limit = end_limit(&antiderivative);
        if !is_unevaluated(&limit) {
            if is_finite(&limit) {
                return Ok(CutEnd::Finite);
            }
            let Some(sign) = infinite_sign(&limit).filter(|_| sign_allowed()) else {
                return Ok(CutEnd::Undecided);
            };
            // The half's integral is +F(end) at an upper end and -F(end) at a lower end.
            return Ok(signed_end(if half.upper { sign } else { -sign }));
        }
    }
    // An unevaluated antiderivative or limit: the definite integral over the half decides.
    match integrand.try_integrate_definite(&var, &lo, &hi) {
        Ok(_) => Ok(CutEnd::Finite),
        Err(e) if e.kind() == ErrorKind::Divergent => {
            let limit = integrand_limit.unwrap_or_else(|| end_limit(&integrand));
            match limit_sign(&limit, infinite_end) {
                // Here the sign is the sign of the integrand, with no negation for a lower end.
                Some(sign) if sign_allowed() => Ok(signed_end(sign)),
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
