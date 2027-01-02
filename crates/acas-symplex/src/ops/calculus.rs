//! The calculus pass of Simplify's walk: `Diff`, `Integral`, `Limit`, `Taylor`, `Sum` and
//! `Product` nodes. A node whose body is a vector or a matrix maps over the body's elements
//! (a matrix through its row vectors), keeping the body's head and shape; a `piecewise` call
//! drops the unreachable cases of a `piecewise` call in its default value (see
//! [`super::piecewise::collapse_repeated_default`]); every other node passes through unchanged.

use acas_i18n::Text;
use std::collections::BTreeSet;

use acas_engine::{Domain, EngineError, EvalSettings, VarDomain};
use acas_expr::build::{add, int, mul, neg, sym};
use acas_expr::exact_number;
use acas_expr::free_variables;
use acas_expr::names::is_piecewise_function;
use acas_expr::relation::is_condition;
use acas_expr::substitute;
use acas_expr::{Expr, Head, Name};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::expr::Ex;

use super::divergence::{
    DefiniteOutcome, Outcome, attempt_definite, classify, constant_factor_divergence,
    simplified_integrand,
};
use super::matrix::{holds_list, is_matrix};
use super::simplify::{numeric_value, rational_literal};
use crate::context::{
    all_names, declare_forced, declared_context, free_names, from_ex, new_context, proved_not_real,
    to_ex, to_ex_in,
};
use crate::present::{
    contains_sym, holds_binder, infinity, is_special_constant, is_undefined_constant, is_zero,
    request_holds_no_i,
};
use crate::to_tree::{MAX_DIFF_ORDER, order_above_cap_message};

/// Evaluates the calculus nodes of `expr` in a fresh symplex context (the children are
/// already evaluated: Simplify's walk is bottom-up). A node whose body is a vector or a matrix
/// is mapped element by element (see [`eval_elementwise`]). A node symplex cannot evaluate — an
/// integral with no closed form, a divergent limit, a series it cannot compute — stays as it
/// was; a definite integral symplex refuses may instead get the `F(b) - F(a)` fallback answer
/// (see [`fallback`]), which pushes [`FALLBACK_WARNING`] to `warnings`. A binder holding a
/// `piecewise` with an undefined condition stays exactly as typed (see [`super::piecewise`]).
/// `bound` names the variables of the binders around the node. A `piecewise` call drops the unreachable cases of a `piecewise` call in its default value
/// (see [`super::piecewise::collapse_repeated_default`]).
pub(crate) fn eval(
    expr: Expr,
    bound: &[Name],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<Expr, EngineError> {
    // The children are already walked, so a sum, product or integral in the default value has
    // become the conditional piecewise of [`eval_sum_or_product`] or [`eval_integral`] by now.
    if matches!(&expr, Expr::Node(head, _) if super::piecewise::is_piecewise_head(head)) {
        return Ok(super::piecewise::collapse_repeated_default(expr));
    }
    if matches!(&expr, Expr::Node(head, _) if head.is_binder())
        && super::piecewise::holds_undefined(&expr, settings)
    {
        return Ok(expr);
    }
    // A list that stays below a scalar body has no symplex tree: the node stays as it is.
    if matches!(&expr, Expr::Node(head, children)
        if head.is_binder()
            && children.first().is_some_and(|body| !is_matrix(body) && holds_list(body)))
    {
        return Ok(expr);
    }
    match &expr {
        Expr::Node(head, children)
            if head.is_binder() && children.first().is_some_and(is_matrix) =>
        {
            eval_elementwise(&expr, head, children, bound, settings, warnings)
        }
        Expr::Node(Head::Diff, children) => eval_diff(&expr, children, settings, warnings),
        Expr::Node(Head::Integral, _) => eval_integral(&expr, Some(bound), settings, warnings),
        Expr::Node(Head::Limit, children) => eval_limit(&expr, children, settings),
        Expr::Node(Head::Taylor, children) => eval_taylor(&expr, children, settings),
        Expr::Node(Head::Sum, children) => eval_sum_or_product(&expr, children, true, settings),
        Expr::Node(Head::Product, children) => {
            eval_sum_or_product(&expr, children, false, settings)
        }
        _ => Ok(expr),
    }
}

/// The variables bound around the children of `node`: those of `bound`, and the variable of
/// `node` when its value is free of that variable. A derivative, an indefinite integral and a
/// Taylor series are again functions of their variable.
pub(crate) fn bound_inside(node: &Expr, bound: &[Name]) -> Vec<Name> {
    let mut inside = bound.to_vec();
    let keeps_variable = matches!(node, Expr::Node(Head::Diff | Head::Taylor, _))
        || matches!(node, Expr::Node(Head::Integral, children) if children.len() == 2);
    if !keeps_variable {
        inside.extend(node.bound_variable().cloned());
    }
    inside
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
    bound: &[Name],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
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
        let result = eval(element_node, bound, settings, warnings).map_err(|error| {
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

/// Names the failing element in a calculus command's `Unsupported`, `Math` or `TooLarge` message:
/// `diff: element 1: <m>`. Only a plain element's error reaches this — a nested list's error
/// already names the innermost element — and every other error kind passes through unchanged.
fn element_error(name: &str, index: usize, error: EngineError) -> EngineError {
    let named = |detail: Text| {
        let english = format!("{name}: element {index}: {detail}");
        Text::new("msg-engine-element", english)
            .arg("name", name)
            .arg("index", index.to_string())
            .arg("detail", detail)
    };
    match error {
        EngineError::Unsupported(m) => EngineError::Unsupported(named(m)),
        EngineError::Math(m) => EngineError::Math(named(m)),
        EngineError::TooLarge(m) => EngineError::TooLarge(named(m)),
        other => other,
    }
}

/// `Diff [f, x, n]`: the `n`th derivative of `f` with respect to `x` (`n = 0` is `f` itself). A
/// variable that is not a symbol, or a negative order, stays unchanged; an order above
/// [`MAX_DIFF_ORDER`], however large, is refused. A body whose `piecewise` conditions mention
/// the variable is differentiated one order at a time, each order's branchwise answer patched
/// at the breakpoints against the previous order's patched answer (see
/// [`super::diff_piecewise`]); otherwise the whole order goes to symplex at once.
fn eval_diff(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<Expr, EngineError> {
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
    let name_str = name.as_str();
    if !super::diff_piecewise::holds_piecewise_mentioning(body, name_str) {
        let (ctx, parts) = setup(node, &[body], settings)?;
        let result = parts[0].diff_n(&ctx.symbol(name_str), n);
        return finish(node, &result);
    }
    // One order at a time, each order checked against the previous order's patched
    // derivative; a point that is `nan` at one order stays `nan` at the next.
    let mut current = body.clone();
    for _ in 0..n {
        let (ctx, parts) = setup(node, &[&current], settings)?;
        let result = parts[0].diff(&ctx.symbol(name_str));
        let branchwise = from_ex(&result)?;
        if holds_binder(&branchwise) {
            return Ok(node.clone());
        }
        current = super::diff_piecewise::patch_derivative(
            &current,
            name_str,
            &branchwise,
            settings,
            warnings,
        )?;
    }
    Ok(current)
}

/// The refusal of a derivative order above [`MAX_DIFF_ORDER`]: same message whether the order
/// just misses the cap or does not fit a `u32` at all.
fn order_above_cap() -> EngineError {
    EngineError::Unsupported(order_above_cap_message())
}

/// `Integral [f, x]` or `[f, x, a, b]`: the indefinite, respectively definite, integral of `f`
/// with respect to `x` (the bounds may be infinite). A variable that is not a symbol stays
/// unchanged. An indefinite integral symplex leaves unevaluated is retried once with the
/// integrand simplified first (see [`integral_with_retry`]); an indefinite answer whose
/// `piecewise` has a `ln` in a value after the first is anchored at `x = 1` (see
/// [`anchor_at_one`]). A definite integral runs the single attempt of [`attempt_definite`], on
/// the integrand and, unless that gave a value or proved divergence, on the simplified
/// integrand when it differs: a value answers, with a warning where it is defined (see
/// [`holds_where_warning`]; only with `bound`, which names the variables bound around the node
/// and is `None` for an integral tried on the way to another answer), a proven divergence is answered by the first of
/// [`divergent_answer`] and [`classify`] that applies, and a refusal is answered by the first
/// of these that applies, each skipping the rest: the constant-factor divergence warning (see
/// [`constant_factor_divergence`]), the conditional closed form (see [`conditional_answer`]),
/// tried only when a parameter is free in the integrand or the bounds, the `F(b) - F(a)`
/// fallback (see [`fallback`]), and the shifted-parameter retry (see [`shifted_answer`]).
fn eval_integral(
    node: &Expr,
    bound: Option<&[Name]>,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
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
            match attempt_definite(&parts[0], &sym, &parts[1], &parts[2])? {
                DefiniteOutcome::Value(expr) => {
                    let value = answered(expr, body, lo, hi, settings, &ctx, warnings)?;
                    if let Some(bound) = bound {
                        // A factor holding the integration variable or a bound name says
                        // nothing about the parameters the answer is spoken of.
                        let on_parameters = |factor: &Expr| {
                            let names = free_names(factor);
                            names.iter().any(|n| *n != name.as_str())
                                && !bound.iter().any(|b| names.contains(b.as_str()))
                        };
                        warnings.extend(holds_where_warning(
                            &value,
                            body,
                            &on_parameters,
                            &ctx,
                            settings,
                        ));
                    }
                    Ok(value)
                }
                DefiniteOutcome::Divergent => {
                    if let Some(answer) = divergent_answer(body, name.as_str(), lo, hi, settings)? {
                        return Ok(answer);
                    }
                    let divergence = classify(body, name.as_str(), lo, hi, settings)?;
                    match divergence.outcome {
                        Outcome::Value(answer) => {
                            answered(answer, body, lo, hi, settings, &ctx, warnings)
                        }
                        Outcome::Warning(warning) => {
                            warnings.push(warning);
                            Ok(node.clone())
                        }
                    }
                }
                DefiniteOutcome::Refused => {
                    // A constant factor symplex cannot sign hides a divergence the rest of the
                    // integrand has on its own.
                    if let Some(warning) = constant_factor_divergence(
                        body,
                        name.as_str(),
                        (lo, hi),
                        (&parts[1], &parts[2]),
                        settings,
                        &ctx,
                        &sym,
                    )? {
                        warnings.push(warning);
                        return Ok(node.clone());
                    }
                    // A value symplex knows only under a condition on a parameter: the plain
                    // attempt refuses it, and a second integration answers it as a piecewise
                    // (see [`conditional_answer`]). That integration cannot help when no
                    // parameter is free in the integrand or the bounds.
                    if has_free_parameter(body, lo, hi, name)
                        && let Some(answer) = conditional_answer(
                            node, &parts[0], &sym, &parts[1], &parts[2], settings,
                        )?
                    {
                        return Ok(answer);
                    }
                    if let Some(answer) = fallback(body, var, lo, hi, settings)? {
                        warnings.push(Text::new("msg-engine-fallback", FALLBACK_WARNING));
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
                    Ok(node.clone())
                }
            }
        }
    }
}

/// Whether the integrand `body` or a bound `lo`, `hi` has a free variable other than the
/// integration variable `name`: the gate for the conditional answer and the `F(b) - F(a)`
/// fallback, which a purely numeric integral does not need.
fn has_free_parameter(body: &Expr, lo: &Expr, hi: &Expr, name: &Name) -> bool {
    let mut free = free_variables(body);
    free.extend(free_variables(lo));
    free.extend(free_variables(hi));
    free.iter().any(|n| n != name)
}

/// The warning an answer carries when it is undefined for some value of a parameter: a value
/// symplex gives without a condition can still hold `ln(abs(a))`. It names the factors that
/// must not vanish and can (see [`super::conditions::holds_only_where`]) and that
/// `on_parameters` accepts. A factor the expression `shown` displays by itself is left out.
/// The value is not wrapped, so that a larger expression works on it. A value that is already
/// a `piecewise` states its own cases.
pub(crate) fn holds_where_warning(
    value: &Expr,
    shown: &Expr,
    on_parameters: &dyn Fn(&Expr) -> bool,
    ctx: &Context,
    settings: &EvalSettings,
) -> Option<Text> {
    if matches!(value, Expr::Node(head, _) if super::piecewise::is_piecewise_head(head)) {
        return None;
    }
    let factors = super::conditions::of(value)
        .iter()
        .filter(|condition| condition.kind == super::conditions::Kind::NonZero)
        .flat_map(|condition| super::conditions::nonzero_factors(&condition.argument))
        .filter(|factor| on_parameters(factor))
        .filter_map(|factor| to_ex(ctx, &factor).ok())
        .collect();
    let values =
        super::conditions::holds_only_where(factors, std::slice::from_ref(shown), settings)
            .iter()
            .flat_map(super::conditions::nonzero_factors)
            .filter(|factor| on_parameters(factor))
            .collect();
    crate::engine::format_holds_where(values, &BTreeSet::new(), None)
}

/// A definite integral's plain `value` answer, with the not-real warning pushed when it
/// applies (see [`not_real_warning`]).
fn answered(
    value: Expr,
    body: &Expr,
    lo: &Expr,
    hi: &Expr,
    settings: &EvalSettings,
    ctx: &Context,
    warnings: &mut Vec<Text>,
) -> Result<Expr, EngineError> {
    if let Some(warning) = not_real_warning(&value, body, lo, hi, settings, ctx) {
        warnings.push(warning);
    }
    Ok(value)
}

/// The warning a definite integral's plain value carries when the value is proved not real in
/// the real domain: the integrand is not real on part of the interval, so the value leaves the
/// reals. The numeric path of Approximate shares this text (see [`super::approximate`]).
pub(crate) fn integrand_not_real_warning() -> Text {
    Text::new(
        "msg-engine-integrand-not-real",
        "the integrand is not real on part of the interval",
    )
}

/// Whether the not-real check applies to a definite integral with integrand `body` and bounds
/// `lo`, `hi`: the real domain and a request written without the imaginary unit. The numeric
/// path of Approximate shares this gate (see [`super::approximate`]).
pub(crate) fn not_real_check_applies(
    settings: &EvalSettings,
    body: &Expr,
    lo: &Expr,
    hi: &Expr,
) -> bool {
    settings.domain == Domain::Real && request_holds_no_i(body, lo, hi)
}

/// The not-real warning for a definite integral's plain `value`: `Some` only when the not-real
/// check applies (see [`not_real_check_applies`]) and the value is proved not real (see
/// [`proved_not_real`]). The written form decides nothing either way — a real value can be
/// written with `i`, and a not-real one without it — so the converted value's imaginary part is
/// the cheap test, and the simplifying proof runs only when that part is nonzero, which keeps
/// real integrals fast.
fn not_real_warning(
    value: &Expr,
    body: &Expr,
    lo: &Expr,
    hi: &Expr,
    settings: &EvalSettings,
    ctx: &Context,
) -> Option<Text> {
    if !not_real_check_applies(settings, body, lo, hi) {
        return None;
    }
    let ex = to_ex(ctx, value).ok()?;
    if ex.as_real_imag().1.is_zero() == Some(true) {
        return None;
    }
    proved_not_real(&ex).then(integrand_not_real_warning)
}

/// The indefinite integral of `integrand` by `attempt`, retried once with the integrand
/// simplified first (see [`simplified_integrand`]) when the first attempt left `node`
/// unevaluated; the retried answer replaces the first only when it evaluates.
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

/// The conditional closed form of a definite integral the plain attempt of [`attempt_definite`]
/// refused. symplex knows such a value only under a condition on a parameter: the piecewise it
/// builds — `piecewise(value, condition, the integral)` — holds the unevaluated integral in its
/// default, so `try_integrate_definite` refuses it and `integrate_definite` returns it.
/// [`conditional_closed_form`] keeps that shape and puts the node itself as the default, so the
/// answer carries no warning. `Ok(None)` when the integration returns no such piecewise or its
/// result does not convert.
fn conditional_answer(
    node: &Expr,
    integrand: &Ex,
    sym: &Ex,
    lo: &Ex,
    hi: &Ex,
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let Ok(converted) = from_ex(&integrand.integrate_definite(sym, lo, hi)) else {
        return Ok(None);
    };
    Ok(conditional_closed_form(node, &converted, settings))
}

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
        || lo.any(is_special_constant)
        || hi.any(is_special_constant)
    {
        return Ok(None);
    }
    if !has_free_parameter(body, lo, hi, name) {
        return Ok(None);
    }
    let indefinite = Expr::Node(Head::Integral, vec![body.clone(), var.clone()]);
    let mut sink = Vec::new();
    let antiderivative = eval_integral(&indefinite, None, settings, &mut sink)?;
    // A condition on the integration variable would be left dangling in a definite answer.
    if holds_binder(&antiderivative)
        || super::diff_piecewise::holds_piecewise_mentioning(&antiderivative, name.as_str())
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
/// that evaluation produced an answer (not the echo) without a warning — a warned answer (the
/// fallback's, or a plain value proved not real, see [`not_real_warning`]) is refused — and
/// with no calculus node left in it, and, for a closed end, only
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
    let s = fresh_name("s", &used);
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
    let result = eval_integral(&shifted_node, None, &shifted_settings, &mut sink)?;
    if result == shifted_node || !sink.is_empty() || holds_binder(&result) {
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

/// A name that occurs in none of `used`: `base`, then `base1`, `base2`, ….
pub(crate) fn fresh_name(base: &str, used: &BTreeSet<&str>) -> String {
    let mut n = 0;
    loop {
        let candidate = if n == 0 {
            base.to_owned()
        } else {
            format!("{base}{n}")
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
    expr.any(|node| is_undefined_constant(node) || zero_base_pow(node))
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
/// node is kept. A closed form that holds only under a condition the declarations do not decide
/// comes back as `piecewise(value, condition, default)`; when the value holds no binder, the
/// answer is that piecewise with the input node as the default (see [`conditional_closed_form`]).
/// With both limits numeric, the body converts with the index among the numeric-limit indices
/// (see [`crate::to_tree::to_tree_in`]): a `comb` call whose only variable is the index stays
/// unknown to symplex, which enumerates a short range term by term, and the integer pass values
/// the small calls once the index is substituted.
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
    let converted = from_ex(&result)?;
    if let Some(answer) = conditional_closed_form(node, &converted, settings) {
        return Ok(answer);
    }
    finish(node, &result)
}

/// The conditional closed form of a sum, product or definite integral, when `converted` is one:
/// a `piecewise(value, condition, default)` call whose value holds no binder (a real closed
/// form) and whose default is a node of `node`'s head. The answer is that piecewise with `node`
/// as the default, so the node stays exactly as it was walked; [`finish`] would drop the closed
/// form, that default being a binder node. The condition gains each nonzero
/// requirement of the value it does not already imply (see [`defined_where`]): the closed form
/// must be defined where its condition holds.
fn conditional_closed_form(node: &Expr, converted: &Expr, settings: &EvalSettings) -> Option<Expr> {
    let Expr::Node(head, args) = converted else {
        return None;
    };
    if !super::piecewise::is_piecewise_head(head) {
        return None;
    }
    let [value, condition, default] = args.as_slice() else {
        return None;
    };
    if holds_binder(value) {
        return None;
    }
    let Expr::Node(node_head, _) = node else {
        return None;
    };
    if !matches!(default, Expr::Node(default_head, _) if default_head == node_head) {
        return None;
    }
    // Tidied here as well as in the answer: simplifying an answer again must build the same
    // condition it already holds, or the node in its default nests a second piecewise.
    let condition =
        super::tidy_conditions::tidy(&defined_where(value, condition, settings), settings);
    Some(Expr::Node(
        head.clone(),
        vec![value.clone(), condition, node.clone()],
    ))
}

/// The condition of a conditional closed form, with each nonzero requirement of the value
/// added that the condition does not already imply: the closed form must be defined where its
/// condition holds. This runs only when the value and the condition hold one free variable
/// between them, and it is the same one — with more variables the condition is returned
/// unchanged. A requirement `u /= 0` the condition implies is left out; anything undecided
/// counts as not implied, and the requirement is added as a further part of the `and`.
fn defined_where(value: &Expr, condition: &Expr, settings: &EvalSettings) -> Expr {
    let value_names = free_names(value);
    if value_names.len() != 1 || value_names != free_names(condition) {
        return condition.clone();
    }
    let Some(name) = value_names.iter().next() else {
        return condition.clone();
    };
    let mut parts = match condition {
        Expr::Node(Head::And, children) => children.clone(),
        other => vec![other.clone()],
    };
    let mut added = false;
    for requirement in super::conditions::of(value) {
        if requirement.kind != super::conditions::Kind::NonZero
            || implied(condition, &requirement.argument, name, settings)
        {
            continue;
        }
        parts.push(Expr::Node(
            Head::Ne,
            vec![requirement.argument.clone(), int(0)],
        ));
        added = true;
    }
    if added {
        Expr::Node(Head::And, parts)
    } else {
        condition.clone()
    }
}

/// Whether the condition implies `u /= 0` in the variable `name`: the solution set of the
/// condition (see [`super::inequality_system::condition_set`]) is a proved subset of the
/// solution set of `u /= 0` — the reals without the zeros of `u`. An unevaluated set, an
/// undecided set operation or a conversion that fails proves nothing.
fn implied(condition: &Expr, u: &Expr, name: &str, settings: &EvalSettings) -> bool {
    let Ok(ctx) = declared_context(condition, settings) else {
        return false;
    };
    let var = ctx.symbol(name);
    let Ok((set, _)) = super::inequality_system::condition_set(condition, &ctx, &var, name) else {
        return false;
    };
    let set = set.simplify();
    if set.has_unevaluated() {
        return false;
    }
    let Ok(u) = to_ex(&ctx, u) else {
        return false;
    };
    let nonzero = ctx.reals().difference(&u.solve_as_set(&var)).simplify();
    if nonzero.has_unevaluated() {
        return false;
    }
    set.is_subset(&nonzero) == Some(true)
}

impl IndexCall {
    /// The sum or product of the terms, or the list of the entries' binders, each through
    /// `eval`; `None` for a held node.
    pub(crate) fn combine(
        self,
        mut eval: impl FnMut(&Expr) -> Result<Expr, EngineError>,
    ) -> Result<Option<Expr>, EngineError> {
        let mut all = |parts: Vec<Expr>| parts.iter().map(&mut eval).collect::<Result<Vec<_>, _>>();
        Ok(match self {
            Self::Held => None,
            Self::Entries { head, binders } => Some(Expr::Node(head, all(binders)?)),
            Self::Terms {
                terms,
                is_sum: true,
            } => Some(add(all(terms)?)),
            Self::Terms {
                terms,
                is_sum: false,
            } => Some(mul(all(terms)?)),
        })
    }
}

/// The most terms a sum/product evaluates term by term.
const MAX_INDEX_TERMS: u64 = 1000;

/// The decision of [`index_call`] and [`waiting_binder`] for a binder node.
pub(crate) enum IndexCall {
    /// The limits are not a short integer range: the node stays as typed, its body not walked.
    Held,
    /// A list body whose entries wait: the list's head over one binder per entry, which the
    /// caller evaluates in turn.
    Entries { head: Head, binders: Vec<Expr> },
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
    Some(match index_terms(body, index, lower, upper) {
        Some(terms) => IndexCall::Terms { terms, is_sum },
        None => IndexCall::Held,
    })
}

/// `body` at each value of `index` from `lower` to `upper`; `None` unless both limits are
/// integer numbers spanning at most [`MAX_INDEX_TERMS`] terms.
fn index_terms(body: &Expr, index: &Name, lower: &Expr, upper: &Expr) -> Option<Vec<Expr>> {
    let (lo, hi) = (integer_limit(lower)?, integer_limit(upper)?);
    let span = &hi - &lo + 1;
    if span < BigInt::from(0) || span > BigInt::from(MAX_INDEX_TERMS) {
        return None;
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
    Some(terms)
}

/// Whether some vector of `expr` has a condition among its elements.
fn lists_a_condition(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Vector, items)
            if items.iter().any(is_condition))
    })
}

/// Whether the evaluated `body` of a binder over `index` only resolves at a value of it: it
/// holds a list, such as that of `element(v, k)`, a list generator over `index`, such as
/// `iterate(f, x, x0, k)`, or a sum or product that itself waits and whose limits mention
/// `index`.
fn needs_value(body: &Expr, index: &str) -> bool {
    body.any(|node| match node {
        Expr::Node(Head::Fn(name), _) if super::lists::is_value_generator(name.as_str()) => {
            free_names(node).contains(index)
        }
        Expr::Node(Head::Sum | Head::Product, children) => match children.as_slice() {
            [inner, Expr::Sym(own), lower, upper] => {
                [lower, upper]
                    .iter()
                    .any(|limit| free_names(limit).contains(index))
                    && needs_value(inner, own.as_str())
            }
            _ => false,
        },
        other => is_matrix(other),
    })
}

/// Whether some entry of a vector or matrix, at any depth, [`needs_value`] of `index`.
fn entry_needs_value(list: &Expr, index: &str) -> bool {
    match list {
        Expr::Node(_, entries) if is_matrix(list) => {
            entries.iter().any(|entry| entry_needs_value(entry, index))
        }
        entry => needs_value(entry, index),
    }
}

/// The decision for a binder whose body, once evaluated, still waits for the bound variable
/// (see [`needs_value`]), or has a list body with such an entry. `asked` is the node before its children
/// are evaluated and `walked` the node after. A sum or product over a short integer range is
/// [`IndexCall::Terms`], each term with its generators evaluated, since only a value of the
/// variable resolves the call; any other binder is [`IndexCall::Held`]. `None` for a node that
/// does not wait.
pub(crate) fn waiting_binder(
    asked: &Expr,
    walked: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<Option<IndexCall>, EngineError> {
    let Expr::Node(head, children) = walked else {
        return Ok(None);
    };
    let (true, Some(body), Some(index)) =
        (head.is_binder(), children.first(), walked.bound_variable())
    else {
        return Ok(None);
    };
    let waits = if is_matrix(body) {
        entry_needs_value(body, index.as_str())
    } else {
        needs_value(body, index.as_str())
    };
    if !waits || super::piecewise::holds_undefined(walked, settings) {
        return Ok(None);
    }
    // A list body is one binder per entry: a sum or product of the whole lists would multiply
    // them as matrices. Each entry's binder decides for itself.
    if is_matrix(body) {
        let Expr::Node(_, typed) = asked else {
            return Ok(None);
        };
        let Some(Expr::Node(list, entries)) = typed.first().filter(|body| is_matrix(body)) else {
            return Ok(None);
        };
        let binders = entries
            .iter()
            .map(|entry| {
                let mut parts = typed.clone();
                parts[0] = entry.clone();
                Expr::Node(head.clone(), parts)
            })
            .collect();
        return Ok(Some(IndexCall::Entries {
            head: list.clone(),
            binders,
        }));
    }
    let is_sum = match head {
        Head::Sum => true,
        Head::Product => false,
        _ => return Ok(Some(IndexCall::Held)),
    };
    // The body as typed takes the values: evaluated for a general index, it can differ from
    // its value at a special one. A derivative in the index cannot take a value at all.
    let (Expr::Node(_, typed), [_, _, lower, upper]) = (asked, children.as_slice()) else {
        return Ok(Some(IndexCall::Held));
    };
    // Equations in a list do not add or multiply into anything, so such a node stays too.
    let terms = typed
        .first()
        .filter(|body| !super::lists::holds_open_binder(body, index) && !lists_a_condition(body))
        .and_then(|body| index_terms(body, index, lower, upper));
    let Some(terms) = terms else {
        return Ok(Some(IndexCall::Held));
    };
    let terms = terms
        .iter()
        .map(|term| super::lists::evaluate_generators(term, settings, warnings))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(IndexCall::Terms { terms, is_sum }))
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
    if holds_binder(&expr) {
        Ok(node.clone())
    } else {
        Ok(expr)
    }
}
