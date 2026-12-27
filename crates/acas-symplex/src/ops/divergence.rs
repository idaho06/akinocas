//! The signed-infinity analysis of a definite integral symplex proved divergent.
//!
//! The analysis cuts the interval at its two bounds, at 0 when 0 lies inside it, and at the
//! integrand's singular points inside it; it splits every segment between neighbouring cuts
//! at an inner point and classifies the cut end of each resulting half locally — finite,
//! `+inf`, `-inf` or undecided — never as an `F(b) - F(a)` difference across the interval.
//! Each half runs in a fresh context that declares the integration variable positive or
//! negative according to the side of 0 the half lies on, and a sign is taken only when the
//! integrand there is provably real and holds no imaginary unit. All infinite ends of one
//! sign with no undecided end give that infinity; both signs, or any undecided end, give no
//! value, only a warning that names the points. The value and the warning alike carry the
//! named points, so a caller wording its own warning reuses the list without parsing the
//! text. The bounds must be constants without free names and the singular points at most
//! sixteen; any computation that fails means undecided, never an error.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::Expr;
use acas_expr::build::{add, div, int, neg, sym};
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::base::interval::IntervalKind;
use symplex::errors::SymplexError;
use symplex::expr::Ex;

use super::student_warnings::{MAX_POLES, print_point};
use crate::context::{declare, declare_forced, free_names, from_ex, new_context, to_ex};
use crate::present::{contains_sym, infinity};

/// The warning of a proven divergence that names no point.
const PLAIN_WARNING: &str = "the integral diverges";

/// The most singular points the analysis cuts the interval at.
const MAX_SINGULAR: usize = 16;

/// The answer of [`classify`]: the signed infinity or the finished warning, and in both cases
/// the points where the integral diverges, so a caller wording its own warning reuses the list
/// without parsing the text.
pub(crate) enum Divergence {
    /// The integral is this signed infinity.
    Value {
        /// The signed infinity.
        answer: Expr,
        /// The printed points where the integral diverges.
        points: Vec<String>,
    },
    /// The integral stays unevaluated with this warning.
    Warning {
        /// The finished warning text.
        warning: String,
        /// The printed points where the integral diverges.
        points: Vec<String>,
    },
}

impl Divergence {
    /// The printed points where the integral diverges, in ascending order, at most [`MAX_POLES`];
    /// empty when the analysis names no point.
    pub(crate) fn points(&self) -> &[String] {
        match self {
            Divergence::Value { points, .. } | Divergence::Warning { points, .. } => points,
        }
    }
}

/// The plain divergence warning, which names no point.
fn plain_warning() -> Divergence {
    Divergence::Warning {
        warning: PLAIN_WARNING.to_owned(),
        points: Vec::new(),
    }
}

/// The divergence analysis of the definite integral of `body` in `var_name` from `lo` to
/// `hi`, which symplex proved divergent. Returns the signed infinity when every end of the
/// interval allows one — negated when the bounds are reversed — and the warning otherwise; both
/// carry the printed points where the integral diverges (see [`Divergence::points`]), empty when
/// no point is named. A bound with a free name, a bound or singular point that is not a number,
/// and a singular set that is unevaluated, not finite or too large give the plain warning; the
/// conversion errors of the request propagate.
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
    let order = compare(lo_bound, hi_bound);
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
    let Ok(singular) = integrand.singularities(&var, Some(&interval)) else {
        return Ok(plain_warning());
    };
    if singular.has_unevaluated() {
        return Ok(plain_warning());
    }
    let Some(points) = singular.as_finite_set() else {
        return Ok(plain_warning());
    };
    if points.len() > MAX_SINGULAR {
        return Ok(plain_warning());
    }
    for point in points {
        let (Ok(typed), Ok(value)) = (from_ex(&point), point.eval_f64()) else {
            return Ok(plain_warning());
        };
        if !value.is_finite() || value <= lo_bound.value() || hi_bound.value() <= value {
            continue;
        }
        cuts.push(Cut::of_point(value, point, typed));
    }
    cuts.sort_by(|a, b| a.value.partial_cmp(&b.value).unwrap_or(Ordering::Equal));
    cuts.dedup_by(|a, b| a.value == b.value);
    // Every segment between neighbouring cuts splits at an inner point, so each half has
    // exactly one cut end to classify.
    let mut ends: Vec<(usize, End)> = Vec::new();
    for index in 0..cuts.len() - 1 {
        let a = &cuts[index];
        let b = &cuts[index + 1];
        let (inner_typed, inner_value) = inner_point(a, b);
        if !(a.value < inner_value && inner_value < b.value) {
            // A split point that rounding pushed onto an end classifies nothing.
            ends.push((index, End::Undecided));
            ends.push((index + 1, End::Undecided));
            continue;
        }
        let inner = Endpoint {
            typed: inner_typed,
            value: inner_value,
        };
        let left = Half {
            upper: false,
            lo: Endpoint {
                typed: a.typed.clone(),
                value: a.value,
            },
            hi: Endpoint {
                typed: inner.typed.clone(),
                value: inner.value,
            },
        };
        let right = Half {
            upper: true,
            lo: inner,
            hi: Endpoint {
                typed: b.typed.clone(),
                value: b.value,
            },
        };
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
            End::Finite => {}
            End::PosInf => {
                positive = true;
                named.insert(*cut);
            }
            End::NegInf => {
                negative = true;
                named.insert(*cut);
            }
            End::Undecided => {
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
        return Ok(Divergence::Warning {
            warning: if points.is_empty() {
                PLAIN_WARNING.to_owned()
            } else {
                format!("the integral diverges at {var_name} = {joined} (inf - inf)")
            },
            points,
        });
    }
    if (positive || negative) && !undecided {
        // The value is that infinity, negated when the bounds were swapped.
        let positive = positive != swapped;
        return Ok(Divergence::Value {
            answer: if positive {
                sym("inf")
            } else {
                neg(sym("inf"))
            },
            points,
        });
    }
    Ok(Divergence::Warning {
        warning: if points.is_empty() {
            PLAIN_WARNING.to_owned()
        } else {
            format!("the integral diverges at {var_name} = {joined}")
        },
        points,
    })
}

/// A bound as an extended value: `-inf`, a finite number, or `inf`.
#[derive(Clone, Copy)]
enum Bound {
    /// `-inf`.
    NegInf,
    /// A finite value.
    Finite(f64),
    /// `inf`.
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

/// The order of two bounds: `-inf` below every finite value, `inf` above.
fn compare(a: Bound, b: Bound) -> Ordering {
    match (a, b) {
        (Bound::Finite(x), Bound::Finite(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => rank(a).cmp(&rank(b)),
    }
}

/// The rank of a bound: 0 for `-inf`, 1 for a finite value, 2 for `inf`.
fn rank(bound: Bound) -> u8 {
    match bound {
        Bound::NegInf => 0,
        Bound::Finite(_) => 1,
        Bound::PosInf => 2,
    }
}

/// A cut point of the interval.
struct Cut {
    /// The numeric value, for ordering; the f64 infinities for the infinite ends.
    value: f64,
    /// The point in the analysis context, for printing.
    ex: Ex,
    /// The point as a typed expression, for conversion into the half contexts.
    typed: Expr,
    /// The sign of an infinite end, `None` for a finite point.
    infinite: Option<Sign>,
}

impl Cut {
    /// The cut of a bound.
    fn of_bound(bound: Bound, ex: Ex, typed: Expr) -> Self {
        let (value, infinite) = match bound {
            Bound::NegInf => (f64::NEG_INFINITY, Some(Sign::Minus)),
            Bound::Finite(value) => (value, None),
            Bound::PosInf => (f64::INFINITY, Some(Sign::Plus)),
        };
        Self {
            value,
            ex,
            typed,
            infinite,
        }
    }

    /// The cut of a finite point.
    fn of_point(value: f64, ex: Ex, typed: Expr) -> Self {
        Self {
            value,
            ex,
            typed,
            infinite: None,
        }
    }
}

/// One end of a half: a typed expression and its numeric value.
struct Endpoint {
    /// The end as a typed expression, for conversion into the half's context.
    typed: Expr,
    /// The end's numeric value.
    value: f64,
}

/// One half of a segment between neighbouring cuts.
struct Half {
    /// Whether the cut end is the half's upper end.
    upper: bool,
    /// The half's lower end.
    lo: Endpoint,
    /// The half's upper end.
    hi: Endpoint,
}

/// The inner point a segment splits at, as a typed expression and a value: the midpoint of
/// two finite ends, 0 for `(-inf, inf)`, `a + 1` for `(a, inf)` and `b - 1` for `(-inf, b)`.
fn inner_point(a: &Cut, b: &Cut) -> (Expr, f64) {
    match (a.infinite, b.infinite) {
        (Some(Sign::Minus), Some(Sign::Plus)) => (int(0), 0.0),
        (None, Some(Sign::Plus)) => (add(vec![a.typed.clone(), int(1)]), a.value + 1.0),
        (Some(Sign::Minus), None) => (add(vec![b.typed.clone(), neg(int(1))]), b.value - 1.0),
        _ => (
            div(add(vec![a.typed.clone(), b.typed.clone()]), int(2)),
            (a.value + b.value) / 2.0,
        ),
    }
}

/// The classification of one half's cut end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// The integral over the half is finite at this end.
    Finite,
    /// The integral over the half diverges to `+inf` at this end.
    PosInf,
    /// The integral over the half diverges to `-inf` at this end.
    NegInf,
    /// The end allows no decision.
    Undecided,
}

/// Classifies the cut end of `half` in a fresh context that declares the integration
/// variable positive or negative according to the side of 0 the half lies on. A finite end
/// where the integrand has a finite one-sided limit is finite; otherwise the one-sided limit
/// of the antiderivative decides — finite gives finite, an exact infinity gives the half's
/// infinity (`+F(end)` at an upper end, `-F(end)` at a lower end); an unevaluated
/// antiderivative or limit falls back to the definite integral over the half, whose
/// divergence takes the sign of the integrand's limit there, with no negation for a lower
/// end. A sign is taken only when the integrand is provably real and holds no imaginary
/// unit; anything else is undecided.
fn classify_end(
    body: &Expr,
    var_name: &str,
    settings: &EvalSettings,
    cut: &Cut,
    half: &Half,
) -> Result<End, EngineError> {
    let assumption = if half.lo.value >= 0.0 {
        Some(Assumption::Positive)
    } else if half.hi.value <= 0.0 {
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
    let lo = to_ex(&ctx, &half.lo.typed)?;
    let hi = to_ex(&ctx, &half.hi.typed)?;
    // A sign is taken only for a provably real integrand without the imaginary unit.
    let sign_allowed = assumption.is_some()
        && integrand.is_real() == Some(true)
        && from_ex(&integrand).is_ok_and(|expr| !contains_sym(&expr, "i"));
    let infinite_end = cut.infinite.is_some();
    // A finite end where the integrand has a finite one-sided limit is finite.
    if !infinite_end && is_finite(&one_sided(&integrand, &var, &end, half.upper)) {
        return Ok(End::Finite);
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
            return Ok(End::Finite);
        }
        let Some(sign) = infinite_sign(&limit) else {
            return Ok(End::Undecided);
        };
        if !sign_allowed {
            return Ok(End::Undecided);
        }
        // The half's integral is +F(end) at an upper end and -F(end) at a lower end.
        let sign = if half.upper { sign } else { opposite(sign) };
        return Ok(signed_end(sign));
    }
    // An unevaluated antiderivative or limit: the definite integral over the half decides.
    match integrand.try_integrate_definite(&var, &lo, &hi) {
        Ok(_) => Ok(End::Finite),
        Err(SymplexError::Divergent { .. }) => {
            let limit = if infinite_end {
                integrand.limit(&var, &end)
            } else {
                one_sided(&integrand, &var, &end, half.upper)
            };
            match limit_sign(&limit, infinite_end) {
                // Here the sign is the sign of the integrand, with no negation for a lower end.
                Some(sign) if sign_allowed => Ok(signed_end(sign)),
                _ => Ok(End::Undecided),
            }
        }
        Err(_) => Ok(End::Undecided),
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
    !has_special(&expr) && !has_binder(&expr)
}

/// Whether the converted `ex` is unevaluated: a leftover binder node or a `zoo`/`nan` leaf.
fn is_unevaluated(ex: &Ex) -> bool {
    let Ok(expr) = from_ex(ex) else {
        return true;
    };
    has_binder(&expr) || has_undefined(&expr)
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

/// The end a sign classifies.
fn signed_end(sign: Sign) -> End {
    if sign == Sign::Plus {
        End::PosInf
    } else {
        End::NegInf
    }
}

/// The opposite sign.
fn opposite(sign: Sign) -> Sign {
    match sign {
        Sign::Plus => Sign::Minus,
        _ => Sign::Plus,
    }
}

/// Whether `expr` holds an `inf`, `zoo` or `nan` leaf.
fn has_special(expr: &Expr) -> bool {
    expr.any(
        |node| matches!(node, Expr::Sym(name) if matches!(name.as_str(), "inf" | "zoo" | "nan")),
    )
}

/// Whether `expr` holds a `zoo` or `nan` leaf.
fn has_undefined(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Sym(name) if matches!(name.as_str(), "zoo" | "nan")))
}

/// Whether `expr` holds a binder node.
fn has_binder(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Node(head, _) if head.is_binder()))
}

/// The printed form of a cut for the warning: `-inf` / `inf` for an infinite end, the
/// canonical point otherwise (see [`print_point`]).
fn print_cut(cut: &Cut) -> Option<String> {
    match cut.infinite {
        Some(Sign::Minus) => Some("-inf".to_owned()),
        Some(Sign::Plus) => Some("inf".to_owned()),
        _ => print_point(&cut.ex),
    }
}
