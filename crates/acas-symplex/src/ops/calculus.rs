//! The calculus pass of Simplify's walk: `Diff`, `Integral`, `Limit`, `Taylor`, `Sum` and
//! `Product` nodes. A node whose body is a vector or a matrix maps over the body's elements
//! (a matrix through its row vectors), keeping the body's head and shape; every other node
//! passes through unchanged. An integral still unevaluated after symplex's first attempt is
//! retried once with its integrand simplified first (see [`simplified_integrand`]); a definite
//! integral symplex proves divergent is `inf` or `-inf` when the integrand's sign is provable on
//! bounds that do not cross 0 (see [`divergent_answer`]) and otherwise when every end of the
//! interval allows one sign (see [`super::divergence`]), and stays unevaluated with a warning
//! that it diverges when the ends do not agree — either answer skips the paths below; one
//! symplex does not prove divergent may still diverge once its variable-free factors are taken
//! out, when the bounds have no free names and the body is a product or quotient with a constant
//! factor that has a free name, and then stays unevaluated with a warning that it diverges for a
//! nonzero constant factor (see [`constant_factor_rest`]), skipping the paths below; otherwise —
//! symplex cannot decide where the integrand is singular — the integral may be answered as the
//! antiderivative at the bounds with a warning (see [`fallback`]), and one still unevaluated
//! after that is retried once with a bound-declared parameter shifted by an end of its interval
//! (see [`shifted_answer`]).

use std::collections::BTreeSet;

use acas_engine::{EngineError, EvalSettings, VarDomain};
use acas_expr::build::{add, div, int, mul, neg, sym};
use acas_expr::exact_number;
use acas_expr::free_variables;
use acas_expr::names::is_piecewise_function;
use acas_expr::substitute;
use acas_expr::{Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;

use super::divergence::Divergence;
use super::matrix::is_matrix;
use super::simplify::{numeric_value, rational_literal};
use crate::context::{
    all_names, declare_forced, declared_context, free_names, from_ex, new_context, to_ex, to_ex_in,
};
use crate::present::{contains_sym, infinity, is_zero};
use crate::to_tree::{MAX_DIFF_ORDER, order_above_cap_message};

/// Evaluates the calculus nodes of `expr` in a fresh symplex context (the children are
/// already evaluated: Simplify's walk is bottom-up). A node whose body is a vector or a matrix
/// is mapped element by element (see [`eval_elementwise`]). A node symplex cannot evaluate — an
/// integral with no closed form, a divergent limit, a series it cannot compute — stays as it
/// was; a definite integral symplex refuses may instead get the `F(b) - F(a)` fallback answer
/// (see [`fallback`]), which pushes [`FALLBACK_WARNING`] to `warnings`. A binder holding a
/// `piecewise` with an undefined condition stays exactly as typed (see [`super::piecewise`]).
pub(crate) fn eval(
    expr: Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    if matches!(&expr, Expr::Node(head, _) if head.is_binder())
        && super::piecewise::holds_undefined(&expr, settings)
    {
        return Ok(expr);
    }
    match &expr {
        Expr::Node(head, children)
            if head.is_binder() && children.first().is_some_and(is_matrix) =>
        {
            eval_elementwise(&expr, head, children, settings, warnings)
        }
        Expr::Node(Head::Diff, children) => eval_diff(&expr, children, settings),
        Expr::Node(Head::Integral, _) => eval_integral(&expr, settings, warnings),
        Expr::Node(Head::Limit, children) => eval_limit(&expr, children, settings),
        Expr::Node(Head::Taylor, children) => eval_taylor(&expr, children, settings),
        Expr::Node(Head::Sum, children) => eval_sum_or_product(&expr, children, true, settings),
        Expr::Node(Head::Product, children) => {
            eval_sum_or_product(&expr, children, false, settings)
        }
        _ => Ok(expr),
    }
}

/// A calculus node whose body (child 0) is a vector or a matrix, mapped element by element:
/// every element of the body becomes the body of the same node (same head, same other
/// children), evaluated recursively — so a matrix maps entry by entry through its row vectors
/// and a vector inside a vector maps too — and the results keep the body's head and shape. An
/// element the command cannot evaluate stays as the command applied to that element.
fn eval_elementwise(
    node: &Expr,
    head: &Head,
    children: &[Expr],
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    let Some(Expr::Node(body_head, elements)) = children.first() else {
        return Ok(node.clone());
    };
    let name = command_name(head);
    let mut results = Vec::with_capacity(elements.len());
    for (index, element) in elements.iter().enumerate() {
        // Only the trailing children are copied: the body is replaced by the element.
        let element_children = std::iter::once(element.clone())
            .chain(children[1..].iter().cloned())
            .collect();
        let element_node = Expr::Node(head.clone(), element_children);
        // A list element maps again inside, where the failing element is named at that inner
        // level, so only a plain element's error gets this level's index.
        let result = eval(element_node, settings, warnings).map_err(|error| {
            if is_matrix(element) {
                error
            } else {
                element_error(name, index + 1, error)
            }
        })?;
        results.push(result);
    }
    Ok(Expr::Node(body_head.clone(), results))
}

/// The command name of a calculus head, for naming a failing element: `diff`, `int`, `lim`,
/// `taylor`, `sum`, `prod`.
fn command_name(head: &Head) -> &'static str {
    match head {
        Head::Diff => "diff",
        Head::Integral => "int",
        Head::Limit => "lim",
        Head::Taylor => "taylor",
        Head::Sum => "sum",
        Head::Product => "prod",
        _ => "calculus",
    }
}

/// Names the failing element in a calculus command's `Unsupported` or `Math` message:
/// `diff: element 1: <m>`. Only a plain element's error reaches this — a nested list's error
/// already names the innermost element — and every other error kind passes through unchanged.
fn element_error(name: &str, index: usize, error: EngineError) -> EngineError {
    let prefix = format!("{name}: element {index}: ");
    match error {
        EngineError::Unsupported(m) => EngineError::Unsupported(format!("{prefix}{m}")),
        EngineError::Math(m) => EngineError::Math(format!("{prefix}{m}")),
        other => other,
    }
}

/// `Diff [f, x, n]`: the `n`th derivative of `f` with respect to `x` (`n = 0` is `f` itself). A
/// variable that is not a symbol, or a negative order, stays unchanged; an order above
/// [`MAX_DIFF_ORDER`], however large, is refused.
fn eval_diff(node: &Expr, children: &[Expr], settings: &EvalSettings) -> Result<Expr, EngineError> {
    let [body, var, order] = children else {
        return Ok(node.clone());
    };
    let (Expr::Sym(name), Expr::Int(n)) = (var, order) else {
        return Ok(node.clone());
    };
    if n.sign() == Sign::Minus {
        return Ok(node.clone());
    }
    let order = u32::try_from(n).map_err(|_| order_above_cap())?;
    if order > MAX_DIFF_ORDER {
        return Err(order_above_cap());
    }
    let n = order as usize;
    if n == 0 {
        return Ok(body.clone());
    }
    let (ctx, parts) = setup(node, &[body], settings)?;
    let result = parts[0].diff_n(&ctx.symbol(name.as_str()), n);
    finish(node, &result)
}

/// The refusal of a derivative order above [`MAX_DIFF_ORDER`]: same message whether the order
/// just misses the cap or does not fit a `u32` at all.
fn order_above_cap() -> EngineError {
    EngineError::Unsupported(order_above_cap_message())
}

/// `Integral [f, x]` or `[f, x, a, b]`: the indefinite, respectively definite, integral of `f`
/// with respect to `x` (the bounds may be infinite). A variable that is not a symbol stays
/// unchanged. An integral symplex leaves unevaluated is retried once with the integrand
/// simplified first (see [`simplified_integrand`]); an indefinite answer whose `piecewise`
/// has a `ln` in a value after the first is anchored at `x = 1` (see [`anchor_at_one`]). A
/// definite integral symplex proves divergent answers `inf` / `-inf` when the sign is provable
/// on bounds that do not cross 0 (see [`divergent_answer`]) or when every end of the interval
/// allows one sign (see [`super::divergence`]), and otherwise stays unevaluated with a warning
/// that it diverges, skipping the paths below; one it does not prove divergent may still diverge
/// with its variable-free factors taken out — bounds without free names, a product or quotient
/// body with a constant factor that has a free name — and then stays unevaluated with a warning
/// that it diverges for a nonzero constant factor (see [`constant_factor_rest`]), skipping the
/// paths below; otherwise it may get the `F(b) - F(a)` fallback answer with a warning (see
/// [`fallback`]); one still unevaluated after that may be answered by shifting a bound-declared
/// parameter by an end of its interval (see [`shifted_answer`]).
fn eval_integral(
    node: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    let Expr::Node(Head::Integral, children) = node else {
        return Ok(node.clone());
    };
    let (body, var, bounds) = match children.as_slice() {
        [body, var] => (body, var, None),
        [body, var, lo, hi] => (body, var, Some((lo, hi))),
        _ => return Ok(node.clone()),
    };
    let Expr::Sym(name) = var else {
        return Ok(node.clone());
    };
    let parts: &[&Expr] = match bounds {
        None => &[body],
        Some((lo, hi)) => &[body, lo, hi],
    };
    let (ctx, parts) = setup(node, parts, settings)?;
    let sym = ctx.symbol(name.as_str());
    match bounds {
        None => {
            let expr = integral_with_retry(node, &parts[0], |integrand| integrand.integrate(&sym))?;
            Ok(anchor_at_one(&expr, var))
        }
        Some((lo, hi)) => {
            let expr = integral_with_retry(node, &parts[0], |integrand| {
                integrand.integrate_definite(&sym, &parts[1], &parts[2])
            })?;
            if expr == *node {
                if proven_divergent(&parts[0], &sym, &parts[1], &parts[2]) {
                    if let Some(answer) = divergent_answer(body, name.as_str(), lo, hi, settings)? {
                        return Ok(answer);
                    }
                    return match super::divergence::classify(body, name.as_str(), lo, hi, settings)?
                    {
                        Divergence::Value { answer, .. } => Ok(answer),
                        Divergence::Warning { warning, .. } => {
                            warnings.push(warning);
                            Ok(expr)
                        }
                    };
                }
                // A constant factor symplex cannot sign hides a divergence the rest of the
                // integrand has on its own.
                if free_names(lo).is_empty()
                    && free_names(hi).is_empty()
                    && let Some(rest) = constant_factor_rest(body, name.as_str())
                    && let Ok(rest_ex) = to_ex(&ctx, &rest)
                    && proven_divergent(&rest_ex, &sym, &parts[1], &parts[2])
                {
                    let divergence =
                        super::divergence::classify(&rest, name.as_str(), lo, hi, settings)?;
                    warnings.push(constant_factor_warning(name.as_str(), divergence.points()));
                    return Ok(expr);
                }
                if let Some(answer) = fallback(body, var, lo, hi, settings)? {
                    warnings.push(FALLBACK_WARNING.to_owned());
                    return Ok(answer);
                }
                if let Some(answer) = shifted_answer(node, body, var, settings)? {
                    return Ok(answer);
                }
                // The integral stays unevaluated: name the points inside the interval where
                // the integrand is not defined, when the bounds are numeric and symplex can
                // list them.
                if free_names(lo).is_empty()
                    && free_names(hi).is_empty()
                    && let Some(warning) = super::student_warnings::pole_warning(
                        &ctx,
                        &parts[0],
                        &sym,
                        name.as_str(),
                        &parts[1],
                        &parts[2],
                    )
                {
                    warnings.push(warning);
                }
            }
            Ok(expr)
        }
    }
}

/// The integral of `integrand` by `attempt`, retried once with the integrand simplified first
/// (see [`simplified_integrand`]) when the first attempt left `node` unevaluated; the retried
/// answer replaces the first only when it evaluates.
fn integral_with_retry(
    node: &Expr,
    integrand: &Ex,
    attempt: impl Fn(&Ex) -> Ex,
) -> Result<Expr, EngineError> {
    let mut expr = finish(node, &attempt(integrand))?;
    if expr == *node {
        let retried = finish(node, &attempt(&simplified_integrand(integrand)))?;
        if retried != *node {
            expr = retried;
        }
    }
    Ok(expr)
}

/// The integrand of the one retry, `ex` simplified by symplex in the same context: `simplify()`
/// normalizes the arithmetic, and the powers are denested because `simplify()`'s size heuristic
/// keeps a quotient like `1/x^(t + 1)` — which arrives as `(x^(t + 1))^(-1)` — nested, while the
/// integrator only recognizes the power form `x^(-t - 1)`.
fn simplified_integrand(ex: &Ex) -> Ex {
    ex.simplify().powdenest(false)
}

/// Whether symplex proves the definite integral of `integrand` in `sym` from `lo` to `hi`
/// divergent: the raw integrand or its simplified form (see [`simplified_integrand`]) refused
/// with `SymplexError::Divergent`. This is the divergence check of [`eval_integral`], run on the
/// whole integrand and on the rest left after the constant factors are taken out.
fn proven_divergent(integrand: &Ex, sym: &Ex, lo: &Ex, hi: &Ex) -> bool {
    matches!(
        integrand.try_integrate_definite(sym, lo, hi),
        Err(SymplexError::Divergent { .. })
    ) || matches!(
        simplified_integrand(integrand).try_integrate_definite(sym, lo, hi),
        Err(SymplexError::Divergent { .. })
    )
}

/// The integrand that remains when the variable-free factors of `body` are taken out, for the
/// constant-factor divergence check of [`eval_integral`]. `Some` only when `body` is a product
/// or quotient — a `Neg` wrapper stripped, a quotient written as a `Div` node or as a `Mul` node
/// with a negative-power factor — and at least one factor does not mention `var` but has a free
/// name: a parameter symplex cannot sign hides the divergence of the whole integrand, while the
/// rest is numeric enough to prove. The rest is the product of the factors that mention `var`,
/// each on its own side of the quotient, and `1` when no factor mentions `var`. `None` for any
/// other body.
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
    Some(match (rest_num.is_empty(), rest_den.is_empty()) {
        (true, true) => int(1),
        (false, true) => product_of(rest_num),
        (true, false) => div(int(1), product_of(rest_den)),
        (false, false) => div(product_of(rest_num), product_of(rest_den)),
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

/// The product of `factors` as one expression: `1` when there are none, the factor itself when
/// there is one (a `Mul` node holds at least two factors), the `Mul` node otherwise.
fn product_of(mut factors: Vec<Expr>) -> Expr {
    match factors.len() {
        0 => int(1),
        1 => factors.remove(0),
        _ => mul(factors),
    }
}

/// The warning that the integral diverges for a nonzero constant factor: with the variable-free
/// factors taken out the rest diverges, so the whole integral diverges unless the factor is
/// zero. Names the points [`super::divergence::classify`] found, and no point when it found none.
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

/// The `inf` / `-inf` answer for a definite integral `[body, var, lo, hi]` that symplex proved
/// divergent: both bounds must be numeric constants (a finite rational, or `inf` / `-inf`) with
/// `lo < hi` that do not cross 0, and the integrand's sign must be provable with `var` declared
/// positive (`lo >= 0`) or negative (`hi <= 0`) while every other name of `body` keeps the
/// request's declarations — provably positive gives `inf`, provably negative `-inf`. A proven
/// divergence of a positive integrand is `+∞`, so the answer is a proof and carries no warning.
/// `Ok(None)` when the rule does not apply (a symbolic bound, reversed bounds, bounds across 0,
/// an undecided sign).
fn divergent_answer(
    body: &Expr,
    name: &str,
    lo: &Expr,
    hi: &Expr,
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let (Some(lo), Some(hi)) = (bound_value(lo), bound_value(hi)) else {
        return Ok(None);
    };
    if lo >= hi {
        return Ok(None);
    }
    let zero = BoundValue::Finite(BigRational::from_integer(BigInt::ZERO));
    let assumption = if lo >= zero {
        Assumption::Positive
    } else if hi <= zero {
        Assumption::Negative
    } else {
        return Ok(None);
    };
    let ctx = new_context();
    declare_forced(&ctx, body, settings, name, &[assumption])?;
    let integrand = to_ex(&ctx, body)?;
    if integrand.is_positive() == Some(true) {
        Ok(Some(sym("inf")))
    } else if integrand.is_negative() == Some(true) {
        Ok(Some(neg(sym("inf"))))
    } else {
        Ok(None)
    }
}

/// A definite integral's bound as an extended rational: `-inf`, a finite value, or `inf`. The
/// variant order is the extended order (`-inf` below everything, `inf` above), so the derived
/// `Ord` compares two bounds.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum BoundValue {
    /// `-inf`.
    NegInf,
    /// A finite rational.
    Finite(BigRational),
    /// `inf`.
    Inf,
}

/// The bound `expr` as an extended rational: `Some` only for a literal `inf` / `-inf` or a
/// finite rational constant — a symbolic bound, and constants like `pi`, `zoo` or `nan`, give
/// `None` (see [`numeric_value`]).
fn bound_value(expr: &Expr) -> Option<BoundValue> {
    match infinity(expr) {
        Some(Sign::Plus) => Some(BoundValue::Inf),
        Some(Sign::Minus) => Some(BoundValue::NegInf),
        _ => numeric_value(expr).map(BoundValue::Finite),
    }
}

/// The warning a fallback answer carries: the antiderivative is taken at the bounds with no
/// check for singularities between them, and declaring the symbols gives a checked answer.
const FALLBACK_WARNING: &str = "Integral taken as F(b) - F(a) with no check for singularities between the bounds; declare the symbols (e.g. a positive) for a checked answer";

/// The `F(b) - F(a)` fallback for a definite integral `[body, var, lo, hi]` that symplex left
/// unevaluated: the antiderivative at the bounds. Eligible only
/// when neither bound mentions `var` or an infinite or undefined constant (`inf`, `zoo`,
/// `nan`), when the body or a bound has a free symbol other than `var` (a purely numeric
/// integral keeps symplex's verdict), and when the indefinite integral `F` of the body (through
/// [`eval_integral`], so the `x = 1` anchoring and the case split come along) is fully evaluated
/// and no `piecewise` in it mentions `var` in a condition. The candidate `F(hi) - F(lo)` (see
/// [`definite_from`]) is simplified once (see [`simplified_once`]) and refused — the integral
/// stays unevaluated — when that answer contains `inf`, `zoo` or `nan`, or a power of the
/// literal zero (see [`refused`]). `Ok(None)` when the fallback does not apply, `Ok(Some)` with
/// the answer otherwise.
fn fallback(
    body: &Expr,
    var: &Expr,
    lo: &Expr,
    hi: &Expr,
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let Expr::Sym(name) = var else {
        return Ok(None);
    };
    if contains_sym(lo, name.as_str())
        || contains_sym(hi, name.as_str())
        || has_special_constant(lo)
        || has_special_constant(hi)
    {
        return Ok(None);
    }
    let mut free = free_variables(body);
    free.extend(free_variables(lo));
    free.extend(free_variables(hi));
    if !free.iter().any(|n| n != name) {
        return Ok(None);
    }
    let indefinite = Expr::Node(Head::Integral, vec![body.clone(), var.clone()]);
    let mut sink = Vec::new();
    let antiderivative = eval_integral(&indefinite, settings, &mut sink)?;
    if has_calculus_node(&antiderivative)
        || piecewise_conditions_mention(&antiderivative, name.as_str())
    {
        return Ok(None);
    }
    let candidate = simplified_once(&definite_from(&antiderivative, var, lo, hi), settings)?;
    if refused(&candidate) {
        return Ok(None);
    }
    Ok(Some(candidate))
}

/// One end of a parameter's declared interval: the bound to shift by, and whether the end
/// is closed (the bound's value itself is allowed).
enum End<'a> {
    /// The lower end (an `Above` declaration): shift `b = L + s`.
    Lower { bound: &'a Expr, closed: bool },
    /// The upper end (a `Below` declaration): shift `b = U - s`.
    Upper { bound: &'a Expr, closed: bool },
}

/// The shifted-parameter retry for a definite integral `node` whose body is `body` in `var`
/// that everything before it left unevaluated (see [`eval_integral`]). The candidate parameter
/// is the first free name of the integrand in name order, other than the integration variable,
/// that the request declares with a bound (`Above` or `Below`); a sign-only declaration does not
/// count. The end shifted by is the `Above` bound when there is one (the lower end `L`), else the
/// `Below` bound (the upper end `U`): the parameter `b` is replaced by `L + s` (lower end) or
/// `U - s` (upper end), with `s` a fresh name — one occurring nowhere in the integral nor in the
/// declarations — declared `Positive` for an open end and `NonNegative` for a closed one; every
/// other symbol keeps its declarations and `b` does not occur in it. The shifted integral runs the
/// same evaluation (see [`eval_integral`], retries included); its answer is accepted only when
/// that evaluation produced an answer (not the echo) without a warning — the fallback's answer
/// is the only warned one — and with no calculus node left in it, and, for a closed end, only
/// when the answer also holds at `s = 0` (the closed end admits the point where the integral
/// may diverge: `b >= 1` lets `b = 1`, where ∫₁^∞ 1/x diverges, so symplex refusing the
/// non-negative shifted symbol is what keeps that case an echo). The accepted answer is unshifted
/// (`s → b - L`, respectively `s → U - b`) and simplified once (see [`simplified_once`]).
/// `Ok(None)` when there is no candidate or the attempt yields no answer; the integral then
/// echoes, and the attempt itself never pushes a warning.
fn shifted_answer(
    node: &Expr,
    body: &Expr,
    var: &Expr,
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let Expr::Sym(var_name) = var else {
        return Ok(None);
    };
    let Some((param, end)) = shift_candidate(body, var_name.as_str(), settings) else {
        return Ok(None);
    };
    let (bound, closed, lower) = match &end {
        End::Lower { bound, closed } => (bound, *closed, true),
        End::Upper { bound, closed } => (bound, *closed, false),
    };
    let Some(value) = exact_number(bound) else {
        return Ok(None);
    };
    let end_expr = rational_literal(&value);
    let used: BTreeSet<&str> = all_names(node)
        .into_iter()
        .chain(settings.assumptions.iter().map(|a| a.var.as_str()))
        .collect();
    let s = fresh_name(&used);
    // `b = L + s` for the lower end, `b = U - s` for the upper end.
    let shifted = if lower {
        add(vec![end_expr.clone(), sym(&s)])
    } else {
        add(vec![end_expr.clone(), neg(sym(&s))])
    };
    // `s > 0` for an open end, `s >= 0` for a closed one.
    let s_domain = if closed {
        VarDomain::NonNegative
    } else {
        VarDomain::Positive
    };
    // Every other symbol keeps its declarations; the shifted one is replaced by `s`.
    let mut shifted_settings = settings.clone();
    shifted_settings
        .assumptions
        .retain(|a| a.var.as_str() != param);
    shifted_settings.assumptions.push(acas_engine::Assumption {
        var: Name::new(&s),
        domain: s_domain,
    });
    let shifted_node = substitute(node, &[(sym(param), shifted)]);
    let mut sink = Vec::new();
    let result = eval_integral(&shifted_node, &shifted_settings, &mut sink)?;
    if result == shifted_node || !sink.is_empty() || has_calculus_node(&result) {
        return Ok(None);
    }
    if closed {
        // The closed end admits `s = 0`: the answer must exist there too.
        let at_zero = simplified_once(
            &substitute(&result, &[(sym(&s), int(0))]),
            &shifted_settings,
        )?;
        if undefined(&at_zero) {
            return Ok(None);
        }
    }
    // Undo the shift: `s = b - L` for the lower end, `s = U - b` for the upper end.
    let undo = if lower {
        add(vec![sym(param), neg(end_expr.clone())])
    } else {
        add(vec![end_expr, neg(sym(param))])
    };
    let unshifted = substitute(&result, &[(sym(&s), undo)]);
    // Simplify once.
    Ok(Some(simplified_once(&unshifted, settings)?))
}

/// The parameter to shift by one of its declared ends, and that end: the first free name of
/// `body` in name order, other than the integration variable `var`, whose request declarations
/// include a bound. The end is the `Above` bound when there is one (the lower end), else the
/// `Below` bound (the upper end). `None` when no such name exists.
fn shift_candidate<'b, 'a>(
    body: &'b Expr,
    var: &str,
    settings: &'a EvalSettings,
) -> Option<(&'b str, End<'a>)> {
    free_names(body)
        .into_iter()
        .filter(|name| *name != var)
        .find_map(|name| {
            // One pass over the name's bound declarations: the `Above` end wins over the
            // `Below` one.
            let mut upper = None;
            for end in settings
                .assumptions
                .iter()
                .filter(|a| a.var.as_str() == name)
                .filter_map(|a| match &a.domain {
                    VarDomain::Above { bound, closed } => Some(End::Lower {
                        bound,
                        closed: *closed,
                    }),
                    VarDomain::Below { bound, closed } => Some(End::Upper {
                        bound,
                        closed: *closed,
                    }),
                    _ => None,
                })
            {
                match end {
                    End::Lower { .. } => return Some((name, end)),
                    End::Upper { .. } if upper.is_none() => upper = Some(end),
                    _ => {}
                }
            }
            upper.map(|end| (name, end))
        })
}

/// A name for the shifted symbol that occurs in none of `used`: `s`, then `s1`, `s2`, ….
fn fresh_name(used: &BTreeSet<&str>) -> String {
    let mut n = 0;
    loop {
        let candidate = if n == 0 {
            "s".to_owned()
        } else {
            format!("s{n}")
        };
        if !used.contains(candidate.as_str()) {
            return candidate;
        }
        n += 1;
    }
}

/// Whether `expr` has a value that does not exist anywhere in its tree: a `zoo` or `nan` leaf,
/// or a power of the literal zero — unlike an `inf`, which is a value (see [`refused`], which
/// refuses `inf` as well).
fn undefined(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Sym(name) if matches!(name.as_str(), "zoo" | "nan"))
            || zero_base_pow(node)
    })
}

/// Whether `node` is a `Pow` whose base is the literal integer zero — `0^(n + 1)` at a zero
/// bound, undefined for a negative exponent.
fn zero_base_pow(node: &Expr) -> bool {
    matches!(node, Expr::Node(Head::Pow, args) if matches!(args.as_slice(), [base, _] if is_zero(base)))
}

/// `F(hi) - F(lo)` for the antiderivative `f` of a definite integral in `var`: every `var`
/// replaced by `hi`, minus the same with `lo`. A `piecewise` answer keeps its conditions and
/// takes the difference in each value (the even-indexed arguments, a final `else` value
/// included); a product with exactly one factor that mentions `var`, that factor a `piecewise`
/// (symplex factors a constant out: `c*piecewise(…)`), takes the difference inside that factor
/// and keeps the other factors.
fn definite_from(f: &Expr, var: &Expr, lo: &Expr, hi: &Expr) -> Expr {
    let Expr::Sym(name) = var else {
        return f.clone();
    };
    let at_hi = [(var.clone(), hi.clone())];
    let at_lo = [(var.clone(), lo.clone())];
    let difference = |value: &Expr| {
        add(vec![
            substitute(value, &at_hi),
            neg(substitute(value, &at_lo)),
        ])
    };
    match f {
        Expr::Node(Head::Fn(func), args) if is_piecewise_function(func.as_str()) => {
            map_piecewise_values(func, args, difference)
        }
        Expr::Node(Head::Mul, factors) => {
            let with_var: Vec<usize> = factors
                .iter()
                .enumerate()
                .filter(|(_, factor)| contains_sym(factor, name.as_str()))
                .map(|(index, _)| index)
                .collect();
            if with_var.len() == 1
                && matches!(&factors[with_var[0]], Expr::Node(Head::Fn(func), _) if is_piecewise_function(func.as_str()))
            {
                let mut factors = factors.clone();
                let index = with_var[0];
                factors[index] = definite_from(&factors[index], var, lo, hi);
                mul(factors)
            } else {
                difference(f)
            }
        }
        _ => difference(f),
    }
}

/// A `piecewise` call with each of its values (the even-indexed arguments, a final `else`
/// value included) mapped through `value`, its conditions unchanged.
fn map_piecewise_values(func: &Name, args: &[Expr], value: impl Fn(&Expr) -> Expr) -> Expr {
    Expr::Node(
        Head::Fn(func.clone()),
        args.iter()
            .enumerate()
            .map(|(index, arg)| {
                if index % 2 == 0 {
                    value(arg)
                } else {
                    arg.clone()
                }
            })
            .collect(),
    )
}

/// Whether `expr` has an `inf`, `zoo` or `nan` symbol leaf anywhere in its tree.
fn has_special_constant(expr: &Expr) -> bool {
    expr.any(is_special_constant)
}

/// Whether `node` is an `inf`, `zoo` or `nan` symbol leaf.
fn is_special_constant(node: &Expr) -> bool {
    matches!(node, Expr::Sym(name) if matches!(name.as_str(), "inf" | "zoo" | "nan"))
}

/// Whether any `piecewise` call in `expr` mentions `name` in one of its conditions (the
/// odd-indexed arguments, the 2nd, 4th, …): a condition on the integration variable would be
/// left dangling in a definite answer.
fn piecewise_conditions_mention(expr: &Expr, name: &str) -> bool {
    expr.any(|node| match node {
        Expr::Node(Head::Fn(func), args) if is_piecewise_function(func.as_str()) => args
            .iter()
            .skip(1)
            .step_by(2)
            .any(|arg| contains_sym(arg, name)),
        _ => false,
    })
}

/// `expr` simplified once in a fresh symplex context with its free variables declared (see
/// [`setup`]): the candidate answer of the fallback, simplified and checked before it is
/// returned.
fn simplified_once(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (_ctx, parts) = setup(expr, &[expr], settings)?;
    from_ex(&parts[0].simplify())
}

/// Whether the simplified fallback candidate `expr` is refused: it contains `inf`, `zoo` or
/// `nan` (a bound sat at a pole or at infinity), or a `Pow` whose base is the literal integer
/// zero (`0^(n + 1)` at a zero bound, undefined for a negative exponent).
fn refused(expr: &Expr) -> bool {
    expr.any(|node| is_special_constant(node) || zero_base_pow(node))
}

/// Anchors a piecewise antiderivative at `x = 1` when a value of a branch after the first
/// (the 3rd, 5th, … argument, the `else` value included) contains a `ln` call: every value `v` of
/// that piecewise becomes `v - v[x := 1]`, its conditions staying unchanged. The antiderivative
/// that vanishes at `x = 1` keeps the case split continuous at the special parameter — the limit
/// of `(x^(n+1) - 1)/(n + 1)` as `n → -1` is `ln(x)`. The answer is walked for piecewise calls,
/// because symplex factors a constant out (`int(c*x^n, x)` answers `c*piecewise(…)`); a
/// piecewise nested in a value of another piecewise is a value like any other, not walked as a
/// piecewise. A `ln` only in the first (generic) value, a piecewise whose later values have no
/// `ln`, and a non-piecewise answer pass through unchanged; symplex simplifies the anchored
/// result afterwards, so `1^(n+1)` and `ln(1)` fold there, not here.
fn anchor_at_one(expr: &Expr, var: &Expr) -> Expr {
    if let Expr::Node(Head::Fn(name), args) = expr
        && is_piecewise_function(name.as_str())
    {
        // The values sit at the even indices (the 1st, 3rd, … argument); those after the first
        // are the indices 2, 4, ….
        if !args.iter().skip(2).step_by(2).any(contains_ln) {
            return expr.clone();
        }
        let at_one = [(var.clone(), int(1))];
        let anchor = |value: &Expr| add(vec![value.clone(), neg(substitute(value, &at_one))]);
        return map_piecewise_values(name, args, anchor);
    }
    match expr {
        Expr::Node(head, children) => Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| anchor_at_one(child, var))
                .collect(),
        ),
        _ => expr.clone(),
    }
}

/// Whether `expr` contains a call of the function `ln` (`Head::Fn` named `ln`) anywhere in its
/// tree; a `ln` inside a value nested in a nested piecewise counts too.
fn contains_ln(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Node(Head::Fn(name), _) if name.as_str() == "ln"))
}

/// Which side of the point a `Limit` node approaches from.
enum LimitSide {
    /// The two-sided limit: both sides must agree.
    Both,
    /// `x → p⁻`.
    Left,
    /// `x → p⁺`.
    Right,
}

/// `Limit [f, x, p]`: the two-sided limit of `f` as `x` approaches `p` (`p` may be infinite).
/// `Limit [f, x, p, dir]` with `dir` the symbol `left` or `right`: the one-sided limit from that
/// side. A variable that is not a symbol, or any other direction, stays unchanged. A limit
/// symplex cannot compute (the two sides differ, the limit oscillates) comes back unevaluated
/// and the node is kept.
fn eval_limit(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let (body, var, point, side) = match children {
        [body, var, point] => (body, var, point, LimitSide::Both),
        [body, var, point, Expr::Sym(dir)] => match dir.as_str() {
            "left" => (body, var, point, LimitSide::Left),
            "right" => (body, var, point, LimitSide::Right),
            _ => return Ok(node.clone()),
        },
        _ => return Ok(node.clone()),
    };
    let Expr::Sym(name) = var else {
        return Ok(node.clone());
    };
    let (ctx, parts) = setup(node, &[body, point], settings)?;
    let var = ctx.symbol(name.as_str());
    let result = match side {
        LimitSide::Both => parts[0].limit(&var, &parts[1]),
        LimitSide::Left => parts[0].limit_left(&var, &parts[1]),
        LimitSide::Right => parts[0].limit_right(&var, &parts[1]),
    };
    finish(node, &result)
}

/// `Taylor [f, x, p, n]` with a non-negative integer degree `n`: the Taylor polynomial of `f`
/// about `p` up to degree `n`, which symplex computes as the series of exclusive order `n + 1`
/// (simplified, so the order term is gone). A variable that is not a symbol, or a degree that is
/// not a non-negative integer fitting the engine's `u32` order, stays unchanged. A series
/// symplex cannot compute comes back with its order term and the node is kept.
fn eval_taylor(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [body, var, point, degree] = children else {
        return Ok(node.clone());
    };
    let (Expr::Sym(name), Expr::Int(n)) = (var, degree) else {
        return Ok(node.clone());
    };
    if n.sign() == Sign::Minus {
        return Ok(node.clone());
    }
    let Some(order) = u32::try_from(n + BigInt::from(1)).ok() else {
        return Ok(node.clone());
    };
    let (ctx, parts) = setup(node, &[body, point], settings)?;
    let var = ctx.symbol(name.as_str());
    let result = parts[0].series(&var, &parts[1], order).simplify();
    finish(node, &result)
}

/// `Sum [f, k, a, b]` (`is_sum`) or `Product [f, k, a, b]`: symplex's `summation` or
/// `product_over` of `f` for `k` from `a` to `b`, either bound possibly infinite. An index that
/// is not a symbol stays unchanged; what symplex cannot compute comes back unevaluated and the
/// node is kept. With both limits numeric, the body converts with the index among the
/// numeric-limit indices (see [`crate::to_tree::to_tree_in`]): a `comb` call whose only variable
/// is the index stays unknown to symplex, which enumerates a short range term by term, and the
/// integer pass values the small calls once the index is substituted.
fn eval_sum_or_product(
    node: &Expr,
    children: &[Expr],
    is_sum: bool,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [body, Expr::Sym(name), lower, upper] = children else {
        return Ok(node.clone());
    };
    let ctx = declared_context(node, settings)?;
    let name_str = name.as_str();
    let indices: &[&str] = if crate::to_tree::numeric_limits(lower, upper) {
        &[name_str]
    } else {
        &[]
    };
    let body = to_ex_in(&ctx, body, indices)?;
    let var = ctx.symbol(name_str);
    let lower = to_ex(&ctx, lower)?;
    let upper = to_ex(&ctx, upper)?;
    let result = if is_sum {
        body.summation(&var, &lower, &upper)
    } else {
        body.product_over(&var, &lower, &upper)
    };
    finish(node, &result)
}

/// The most terms a sum/product over a matrix call evaluates term by term.
const MAX_INDEX_TERMS: u64 = 1000;

/// The decision of [`index_call`] for a sum/product node.
pub(crate) enum IndexCall {
    /// The limits are not a short integer range: the node stays as typed, its body not walked.
    Held,
    /// The body with each index value substituted, in range order; the caller evaluates the
    /// terms and combines them with the node's head.
    Terms { terms: Vec<Expr>, is_sum: bool },
}

/// A sum/product whose body holds a call of [`super::solve::GENERIC_CALLS`] over the index,
/// decided before the walk descends into the body — which would evaluate the call once for
/// general index values, a wrong answer at the special index values. With both limits integer
/// numbers spanning at most [`MAX_INDEX_TERMS`] terms, [`IndexCall::Terms`] with the body at
/// each index value; otherwise [`IndexCall::Held`]. The same holds for a sum/product whose
/// index is in the limits of such a sum inside it. Any other binder around a held node is held.
/// `None` for every other node, and for a node
/// holding a `piecewise` condition with an undefined side, which stays as typed either way (see
/// [`super::piecewise::holds_undefined`]).
pub(crate) fn index_call(node: &Expr, settings: &EvalSettings) -> Option<IndexCall> {
    let Expr::Node(head, children) = node else {
        return None;
    };
    if !head.is_binder() {
        return None;
    }
    if super::piecewise::holds_undefined(node, settings) {
        return None;
    }
    // A binder converts its body to symplex, which holds no matrix: around a sum or product
    // that stays as typed, it stays as typed too.
    let held = || holds_held(children.first()?, settings).then_some(IndexCall::Held);
    let is_sum = match head {
        Head::Sum => true,
        Head::Product => false,
        _ => return held(),
    };
    let [body, Expr::Sym(index), lower, upper] = children.as_slice() else {
        return None;
    };
    // The body must hold a generic matrix call whose argument mentions the index free of the
    // binders around it.
    let mut found = Vec::new();
    super::special_values::collect_calls(body, &mut Vec::new(), &mut found, settings);
    let over_index = found.iter().any(|(_, arg, bound)| {
        free_names(arg).contains(index.as_str())
            && !bound.iter().any(|name| name.as_str() == index.as_str())
    });
    if !over_index && !limits_over_index(body, index.as_str(), settings) {
        return held();
    }
    let (Some(lo), Some(hi)) = (integer_limit(lower), integer_limit(upper)) else {
        return Some(IndexCall::Held);
    };
    let span = &hi - &lo + 1;
    if span < BigInt::from(0) || span > BigInt::from(MAX_INDEX_TERMS) {
        return Some(IndexCall::Held);
    }
    let mut terms = Vec::new();
    let mut value = lo;
    while value <= hi {
        terms.push(substitute(
            body,
            &[(Expr::Sym(index.clone()), Expr::Int(value.clone()))],
        ));
        value += 1;
    }
    Some(IndexCall::Terms { terms, is_sum })
}

/// Whether some node of `expr` is one [`index_call`] holds.
fn holds_held(expr: &Expr, settings: &EvalSettings) -> bool {
    let Expr::Node(_, children) = expr else {
        return false;
    };
    matches!(index_call(expr, settings), Some(IndexCall::Held))
        || children.iter().any(|child| holds_held(child, settings))
}

/// Whether `expr` has a sum or product that [`index_call`] holds and whose limits mention
/// `index`: substituting a value of `index` can give it the integer limits it needs.
fn limits_over_index(expr: &Expr, index: &str, settings: &EvalSettings) -> bool {
    let Expr::Node(head, children) = expr else {
        return false;
    };
    let here = matches!(head, Head::Sum | Head::Product)
        && matches!(index_call(expr, settings), Some(IndexCall::Held))
        && children
            .iter()
            .skip(2)
            .any(|limit| free_names(limit).contains(index));
    here || children
        .iter()
        .any(|child| limits_over_index(child, index, settings))
}

/// The integer value of a sum/product limit: an exact integer number, else `None`.
fn integer_limit(expr: &Expr) -> Option<BigInt> {
    let value = numeric_value(expr)?;
    value.is_integer().then(|| value.numer().clone())
}

/// The shared start of every calculus evaluation: a fresh context with `node`'s free variables
/// declared (see [`declared_context`]), and `parts` converted in it (see [`to_ex`]).
fn setup(
    node: &Expr,
    parts: &[&Expr],
    settings: &EvalSettings,
) -> Result<(Context, Vec<Ex>), EngineError> {
    let ctx = declared_context(node, settings)?;
    let converted = parts
        .iter()
        .map(|part| to_ex(&ctx, part))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((ctx, converted))
}

/// Converts a computed result back to our AST. A result that still contains a calculus node
/// (`Diff`, `Integral`, `Limit`, `Taylor`, `Sum` or `Product` — for a limit an unevaluated `Limit` form, for a
/// series the remaining order term) is an unevaluated result, so the original node is kept
/// instead.
fn finish(node: &Expr, result: &Ex) -> Result<Expr, EngineError> {
    let expr = from_ex(result)?;
    if has_calculus_node(&expr) {
        Ok(node.clone())
    } else {
        Ok(expr)
    }
}

/// Whether `expr` contains a calculus node anywhere (a binder head, see [`Head::is_binder`]).
fn has_calculus_node(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Node(head, _) if head.is_binder()))
}
