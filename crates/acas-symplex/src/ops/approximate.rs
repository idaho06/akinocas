//! Approximate: the Approximate operation, and the precision pass ([`apply_precision`]) the
//! engine applies to the results of the other operations for the session's precision mode.

use acas_engine::{
    Capability, Domain, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind, Precision,
    SimplifyOptions,
};
use acas_expr::build::{add, div, func, mul, neg};
use acas_expr::lexer::LexErrorKind;
use acas_expr::names::is_number_function;
use acas_expr::{Decimal, Expr, Head, Name, ParseErrorKind, parse_canonical, print_canonical};
use acas_i18n::Text;
use num_bigint::Sign;
use num_rational::BigRational;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::prelude::Ex;

use super::calculus::{integrand_not_real_warning, not_real_check_applies};
use super::simplify::{numeric_value, rational_literal};
use crate::context::{
    declared_context, has_free_variable, math, radian_settings, to_ex, to_radians,
};
use crate::ops::divergence::{PLAIN_WARNING, proved_numerically};
use crate::ops::integers::MAX_COMB_K;
use crate::present::{contains_sym, infinity, is_undefined_constant};
use crate::to_tree::BINOMIAL;

/// What Approximate adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Approximate)]
}

/// Approximates `expr` to `digits` significant digits. A relation is approximated side by
/// side and keeps the head the user typed; any other expression is walked whole (see
/// [`walk`]). The result is the one expression with every maximal numeric subterm that is not
/// an integer replaced by its decimal value; an integer call with no value is kept and its
/// arguments approximated (see [`subterm_value`]).
pub(crate) fn approximate(
    expr: &Expr,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    super::per_side(expr, |e| {
        walk(e, Value::Decimal(Divergent::Error), digits, settings)
    })
}

/// An Approximate request's output: [`approximate`]'s one result, with a warning when an
/// integral in it leaves the reals (see [`leaves_the_reals`]).
pub(crate) fn run(expr: &Expr, digits: u32, settings: &EvalSettings) -> EngineResponse {
    let result = approximate(expr, digits, settings)?;
    let warning =
        leaves_the_reals(expr, &result, digits, settings).then(integrand_not_real_warning);
    Ok(EngineOutput {
        results: vec![result],
        note: None,
        warning,
    })
}

/// Whether a definite integral in `expr` makes the `result` complex under the not-real check
/// (see [`not_real_check_applies`]). Each integral is valued on its own, since `i` can come from
/// another term; only a complex result pays for that. A printed `i` is a proof: symplex prints
/// an imaginary part only when it is certainly not zero.
fn leaves_the_reals(expr: &Expr, result: &Expr, digits: u32, settings: &EvalSettings) -> bool {
    settings.domain == Domain::Real
        && contains_sym(result, "i")
        && expr.any(|node| match node {
            Expr::Node(Head::Integral, parts) => {
                matches!(parts.as_slice(), [body, _, lo, hi] if not_real_check_applies(settings, body, lo, hi))
                    && approximate(node, digits, settings)
                        .is_ok_and(|value| contains_sym(&value, "i"))
            }
            _ => false,
        })
}

/// Applies the session's precision to every result of a successful Simplify, Expand, Factor
/// or Solve, after the engine's last step on them: `Precision::Exact` leaves the output as it
/// is, while `Precision::Approximate` and `Precision::Mixed` value every result with
/// `precision_digits` significant digits (see [`precision_result`]). The Check and
/// Approximate operations never come here.
pub(crate) fn apply_precision(output: EngineOutput, settings: &EvalSettings) -> EngineResponse {
    let value = match settings.precision {
        Precision::Exact => return Ok(output),
        Precision::Approximate => Value::Decimal(Divergent::Keep),
        Precision::Mixed => Value::Mixed,
    };
    let digits = settings.precision_digits;
    let mut results = Vec::with_capacity(output.results.len());
    for result in output.results {
        results.push(precision_result(&result, value, digits, settings)?);
    }
    Ok(EngineOutput {
        results,
        note: output.note,
        warning: output.warning,
    })
}

/// One result of the precision pass, walked subterm by subterm like [`run`] walks its
/// expression (see [`walk`]), a relation side by side, see [`super::per_side`].
fn precision_result(
    result: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    super::per_side(result, |expr| walk(expr, value, digits, settings))
}

/// What the walk does with a definite integral Simplify leaves unevaluated with a divergence
/// warning when its decimal evaluation fails: the Approximate command reports the warning text
/// as the error, while the precision pass keeps the integral as it is — Simplify's warning is
/// already on the output.
#[derive(Clone, Copy)]
enum Divergent {
    /// Report the warning text as `EngineError::Math`.
    Error,
    /// Keep the integral as it is, with no error.
    Keep,
}

/// How the walk values one maximal numeric subterm: as one decimal (the Approximate command and
/// `Precision::Approximate`), or with the exact rationals kept (`Precision::Mixed`, see
/// [`mixed_value`]). The decimal form carries what a divergent definite integral does (see
/// [`Divergent`]).
#[derive(Clone, Copy)]
enum Value {
    Decimal(Divergent),
    Mixed,
}

/// Walks `expr` in a single bottom-up pass (see [`walk_node`]): a maximal numeric subterm that
/// is not an integer is replaced by its value (see [`subterm_value`]); an integer stays
/// exact, and anything else keeps its shape with its children walked, so a sum keeps its order
/// and nothing is reordered or re-simplified. A part holding a `piecewise` with an undefined
/// condition is mapped past by [`super::piecewise::map_held`], which sends the rest to
/// [`walk_held_free`].
fn walk(
    expr: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    super::piecewise::map_held(expr, settings, &|e| {
        walk_held_free(e, value, digits, settings)
    })
}

/// [`walk`]'s pass over a part with nothing held, so no node in it is tested by the guard.
fn walk_held_free(
    expr: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    match walk_node(expr, value, digits, settings)? {
        Walked::Integer(expr) | Walked::Rewritten(expr) => Ok(expr),
        Walked::Numeric => subterm_value(expr, value, digits, settings),
    }
}

/// The value of one maximal numeric subterm under `value`. A subterm holding an integer call
/// that has no value (`gcd` of non-integers, say) is not an error: its head is kept and each
/// child walked, down to the call itself. A sum or product is not kept that way — its terms
/// take a value only once the index is substituted, so the error stands for a caller that
/// simplifies first (see [`crate::engine`]). A matrix function of a square matrix is the
/// exception with no size limit: it is evaluated exactly (see [`super::matrix::analysis`]) and
/// each element of the result is valued as a number; a refusal keeps the call as typed. Any
/// other failure is reported.
fn subterm_value(
    expr: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // A matrix function of a square matrix: the exact matrix, then each element as a number.
    // The evaluation runs in radians (see [`to_radians`]), since this path skips the degree-mode
    // boundary, and the elements are valued in radians with it.
    if let Some((function, arg)) = super::matrix::analysis_call(expr) {
        let radian = radian_settings(settings);
        let arg = to_radians(arg, settings).into_owned();
        return match super::matrix::analysis::evaluate(function, &arg, &radian) {
            Ok(Some(evaluated)) => super::per_side(&evaluated, |cell| {
                walk_held_free(cell, value, digits, &radian)
            }),
            _ => Ok(expr.clone()),
        };
    }
    let result = match value {
        Value::Decimal(divergent) => decimal_value(expr, divergent, digits, settings),
        Value::Mixed => mixed_value(expr, digits, settings),
    };
    let Err(error) = result else {
        return result;
    };
    match expr {
        Expr::Node(head, children)
            if holds_integer_call(expr) && !matches!(head, Head::Sum | Head::Product) =>
        {
            let children = children
                .iter()
                .map(|child| walk_held_free(child, value, digits, settings))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Expr::Node(head.clone(), children))
        }
        _ => Err(error),
    }
}

/// The value of one maximal numeric subterm under `Precision::Mixed`, computed from a radians
/// copy of the subterm (see [`to_radians`]) converted by [`to_ex_numeric`]. An exact rational
/// is left as it is (`1/3` stays `1/3`) — the original expression, not the copy. A complex
/// number whose real part is rational keeps that part exact and approximates the imaginary
/// one, so a root of `x^2 - 5x + 7 = 0` becomes `5/2 - 0.866025*i`. Any other number is
/// approximated as a whole (see [`decimal_value`]), so `3*sqrt(2)` becomes `4.24264` and a
/// sum of a rational and a real irrational (`1/3 + sqrt(2)`) becomes `1.74755`.
fn mixed_value(expr: &Expr, digits: u32, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = declared_context(expr, settings)?;
    let radians = to_radians(expr, settings).into_owned();
    let value = to_ex_numeric(&ctx, &radians)?.eval();
    if value.as_rational().is_some() || value.is_rational() == Some(true) {
        return Ok(expr.clone());
    }
    let (re, im) = value.as_real_imag();
    let re = re.simplify();
    let im = im.simplify();
    if im.is_zero() != Some(true)
        && let Some(re_value) = crate::num::rational(&re)
    {
        return rational_and_decimal_imag(&re_value, &im, digits);
    }
    // `Value::Mixed` is the precision pass's, so a divergent integral stays as it is.
    decimal_value(expr, Divergent::Keep, digits, settings)
}

/// The expression `re + im*i` with the rational `re_value` kept exact and `im` approximated to
/// `digits` significant digits: `5/2 - 0.866025*i`.
fn rational_and_decimal_imag(
    re_value: &BigRational,
    im: &Ex,
    digits: u32,
) -> Result<Expr, EngineError> {
    let text = im.eval_decimal(digits).map_err(math)?;
    let combined = if re_value.numer().sign() == Sign::NoSign {
        format!("{text}*i")
    } else {
        let re = print_canonical(&rational_literal(re_value));
        match text.strip_prefix('-') {
            Some(magnitude) => format!("{re} - {magnitude}*i"),
            None => format!("{re} + {text}*i"),
        }
    };
    parse_printed(&combined)
}

/// One subterm of the walk: an integer kept exact, a numeric subterm that is not an integer
/// (evaluated as a whole by the nearest non-numeric ancestor, or by [`walk`] at the root), or a
/// non-numeric subterm rebuilt with its children walked.
enum Walked {
    Integer(Expr),
    Numeric,
    Rewritten(Expr),
}

/// The pass behind [`walk_held_free`], a single bottom-up traversal: every node learns from its
/// children whether it is numeric (no child is non-numeric), so no subtree is walked twice. A
/// numeric subterm is evaluated exactly once — as a whole, by its nearest non-numeric ancestor
/// (or by [`walk_held_free`] at the root) — the same maximal numeric subterms a top-down walk
/// evaluates. It runs only on parts with nothing held (see [`walk`]), so no `piecewise` guard
/// test appears here; a numeric child that is a list node stays as typed where no evaluation
/// would remove the list.
fn walk_node(
    expr: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Walked, EngineError> {
    if is_integer(expr) {
        return Ok(Walked::Integer(expr.clone()));
    }
    match expr {
        // A binder with no free variable (`int(t, t, 0, 1)`, `sum(1/k, k, 1, 3)`, a root of a
        // polynomial without parameters) is a number as a whole: its bound variable is not
        // free, so it is not walked leaf by leaf.
        Expr::Node(head, _)
            if (head.is_binder() || head.is_root_of()) && !has_free_variable(expr) =>
        {
            Ok(Walked::Numeric)
        }
        Expr::Node(head, children) => {
            let mut walked = Vec::with_capacity(children.len());
            let mut numeric = true;
            for child in children {
                let child_walked = walk_node(child, value, digits, settings)?;
                // A call of a function that takes a number, left holding a list, is
                // kept as typed below, so it is never valued as a whole: no evaluation
                // removes the list. A matrix function of a square matrix is valued by its
                // own evaluation (see [`subterm_value`]), so a node holding one is never
                // numeric as a whole either — no symplex tree holds the list.
                numeric &= !matches!(child_walked, Walked::Rewritten(_))
                    && !(super::matrix::is_matrix(child) && keeps_list_argument(head, child))
                    && super::matrix::analysis_call(child).is_none();
                walked.push(child_walked);
            }
            if numeric {
                // The whole subterm is numeric: the ancestor (or the root) evaluates the
                // original once, so no rewrite is built here.
                Ok(Walked::Numeric)
            } else {
                // A rebuilt sibling that still holds a list is stuck: nothing evaluates it
                // away, so a list next to it stays as typed as well.
                let sibling_holds_list = walked.iter().any(|child_walked| {
                    matches!(child_walked, Walked::Rewritten(expr) if super::matrix::holds_list(expr))
                });
                let children = children
                    .iter()
                    .zip(walked)
                    .map(|(child, child_walked)| match child_walked {
                        Walked::Integer(expr) | Walked::Rewritten(expr) => Ok(expr),
                        // A list node is kept as typed where no evaluation removes it: a
                        // call's list argument (the call itself stays unevaluated), and a
                        // list next to a stuck sibling. Valuing it would only fail, since no
                        // symplex tree holds a list (see [`super::matrix::is_matrix`]).
                        Walked::Numeric
                            if super::matrix::is_matrix(child)
                                && (matches!(
                                    head,
                                    Head::Fn(_)
                                        | Head::Call(_)
                                        | Head::Factorial
                                        | Head::DoubleFactorial
                                ) || sibling_holds_list) =>
                        {
                            Ok(child.clone())
                        }
                        Walked::Numeric => subterm_value(child, value, digits, settings),
                    })
                    .collect::<Result<Vec<_>, EngineError>>()?;
                Ok(Walked::Rewritten(Expr::Node(head.clone(), children)))
            }
        }
        leaf => {
            if is_numeric(leaf) {
                Ok(Walked::Numeric)
            } else {
                Ok(Walked::Rewritten(leaf.clone()))
            }
        }
    }
}

/// Whether a node with this head stays unevaluated holding the list argument `child`, kept as
/// typed: a function that takes a number ([`is_number_function`]) and the factorials. No
/// evaluation removes such a list, so valuing the node as a whole could only fail — except
/// `exp`, `ln` and `sqrt` of a square matrix, which the matrix evaluation answers (see
/// [`super::matrix::analysis`]), so they go through it instead. A call that works on lists — a
/// matrix function, say — is not kept: valuing it fails here, and the caller's simplify-first
/// fallback evaluates it (see [`crate::engine`]).
fn keeps_list_argument(head: &Head, child: &Expr) -> bool {
    match head {
        Head::Fn(name) => {
            is_number_function(name.as_str())
                && !(matches!(name.as_str(), "exp" | "ln" | "sqrt")
                    && super::matrix::square_matrix_node(child))
        }
        Head::Factorial | Head::DoubleFactorial => true,
        _ => false,
    }
}

/// Whether `expr` is an integer: an `Int`, or the negation of one. Integers stay exact
/// (`2` → `2`, `123456789` → `123456789`).
fn is_integer(expr: &Expr) -> bool {
    match expr {
        Expr::Int(_) => true,
        Expr::Node(Head::Neg, children) => matches!(children.as_slice(), [Expr::Int(_)]),
        _ => false,
    }
}

/// Whether `expr` holds no free variable, so symplex can evaluate it: no `Sym` leaf other
/// than the constants (`pi`, `e`, `i`, `inf`, `zoo`, `nan`) (a symbol or a function of a free
/// variable is not numeric and stays) — see [`has_free_variable`].
fn is_numeric(expr: &Expr) -> bool {
    !has_free_variable(expr)
}

/// Whether `expr` holds a call of an integer function (see [`super::integers`]).
fn holds_integer_call(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _)
            if super::integers::is_integer_call(name.as_str()))
    })
}

/// Converts a numeric subterm to a symplex value (see [`to_ex`]), with every `mod`, `comb` and
/// `perm` call written in a form symplex values for non-integer arguments too (see
/// [`valuable_call`]).
fn to_ex_numeric(ctx: &Context, expr: &Expr) -> Result<Ex, EngineError> {
    // The rewrite copies the whole tree, so it runs only where there is a call to rewrite.
    if holds_integer_call(expr) {
        to_ex(ctx, &expr.map_bottom_up(|node| valuable_call(ctx, node)))
    } else {
        to_ex(ctx, expr)
    }
}

/// The value of an argument as an f64, read through symplex: the same reading [`has_small_count`]
/// gives a factor count.
fn arg_value(ctx: &Context, expr: &Expr) -> Option<f64> {
    to_ex(ctx, expr)
        .ok()
        .and_then(|ex| ex.eval_decimal(17).ok())
        .and_then(|text| text.parse::<f64>().ok())
}

/// Whether the value of `k`, the factor count of a `comb` or `perm` call, is within
/// [`MAX_COMB_K`] in size: symplex computes either one without a bound of its own.
fn has_small_count(ctx: &Context, k: &Expr) -> bool {
    arg_value(ctx, k).is_some_and(|k| k.abs() <= MAX_COMB_K as f64)
}

/// Whether a `perm(n, k)` call may be valued as symplex's `falling_factorial`: `k` within
/// [`MAX_COMB_K`] and not negative, and `n` not a negative integer — the refusals of the
/// integer pass (see [`super::integers`]), whose unevaluated call the rewrite would otherwise
/// replace by a value it does not have.
fn valued_perm(ctx: &Context, n: &Expr, k: &Expr) -> bool {
    let Some(k) = arg_value(ctx, k) else {
        return false;
    };
    if k < 0.0 || k > MAX_COMB_K as f64 {
        return false;
    }
    !arg_value(ctx, n).is_some_and(|n| n < 0.0 && n.fract() == 0.0)
}

/// `comb(n, k)` as symplex's `binomial` and `perm(n, k)` as its `falling_factorial` where the
/// call may be valued (see [`has_small_count`] and [`valued_perm`]), and `mod(a, b)` as the
/// floor remainder `a - b*floor(a/b)`, or `a` for a zero `b`. Any other node is returned
/// unchanged.
fn valuable_call(ctx: &Context, node: Expr) -> Expr {
    let Expr::Node(Head::Fn(name), children) = &node else {
        return node;
    };
    let [a, b] = children.as_slice() else {
        return node;
    };
    match name.as_str() {
        "comb" if has_small_count(ctx, b) => {
            Expr::Node(Head::Fn(Name::new(BINOMIAL)), children.clone())
        }
        "perm" if valued_perm(ctx, a, b) => {
            Expr::Node(Head::Fn(Name::new("falling_factorial")), children.clone())
        }
        "mod" if numeric_value(b).is_some_and(|b| b.numer().sign() == Sign::NoSign) => a.clone(),
        "mod" => {
            let floor = func("floor", vec![div(a.clone(), b.clone())]);
            add(vec![a.clone(), neg(mul(vec![b.clone(), floor]))])
        }
        _ => node,
    }
}

/// The decimal value of one numeric subterm in a fresh symplex context with the subterm's
/// free variables declared (see [`declared_context`]): the subterm alone is converted to
/// radians (see [`to_radians`]) and to a symplex value (see [`to_ex_numeric`]), then evaluated
/// to `digits` significant digits, correctly rounded by symplex, with no padding (`1/8` →
/// `0.125`). An infinite or undefined value (`1/0`, `0/0`, `inf`) has no finite decimal form,
/// so `eval_decimal` fails on it: the subterm is then simplified exactly (see
/// [`failed_simplify`]) and kept as that value (`zoo`, `nan`, `inf`, `-inf`). A definite
/// integral Simplify leaves unevaluated with a divergence warning is handled as `divergent`
/// decides (see [`Divergent`]); any other evaluation failure is a math error (see
/// [`evaluation_error`]). The printed text is parsed back (see [`parse_printed`]).
fn decimal_value(
    expr: &Expr,
    divergent: Divergent,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let ctx = declared_context(expr, settings)?;
    let radian = radian_settings(settings);
    let radians = to_radians(expr, settings).into_owned();
    let ex = to_ex_numeric(&ctx, &radians)?;
    let text = match ex.eval_decimal(digits) {
        Ok(text) => text,
        Err(e) => match failed_simplify(&radians, &radian) {
            FailedSimplify::Value(value) => return Ok(value),
            FailedSimplify::DivergentIntegral(warning) => {
                return match divergent {
                    Divergent::Error => Err(EngineError::Math(warning)),
                    Divergent::Keep => Ok(expr.clone()),
                };
            }
            FailedSimplify::Other => return Err(evaluation_error(&radians, e)),
        },
    };
    parse_printed(&text)
}

/// The message for an integral whose numeric value symplex cannot vouch for to any digit.
const UNRELIABLE_INTEGRAL: &str =
    "no reliable numeric value for this integral; try rewriting the integrand";

/// The math error for a subterm `eval_decimal` refuses: the kind mapping of [`math`], except
/// that an integral that runs out of precision or budget, or whose quadrature does not settle,
/// gets one the user can act on, and a lone integral whose divergence symplex proved gets the
/// warning of [`proved_numerically`].
fn evaluation_error(expr: &Expr, e: SymplexError) -> EngineError {
    if matches!(
        e,
        SymplexError::PrecisionExhausted { .. }
            | SymplexError::ComputationFailed { .. }
            | SymplexError::BudgetExhausted { .. }
    ) && expr.any(|node| matches!(node, Expr::Node(Head::Integral, _)))
    {
        EngineError::Math(Text::new(
            "msg-engine-unreliable-integral",
            UNRELIABLE_INTEGRAL,
        ))
    } else if let SymplexError::Divergent { reason, .. } = &e
        && let Some(warning) = proved_numerically(expr, reason)
    {
        EngineError::Math(warning)
    } else {
        math(e)
    }
}

/// Parses the canonical text of a value symplex printed as a decimal. A result whose power of
/// ten is past the decimal cap ([`Decimal::MAX_EXP10`] — symplex prints it as e.g. `1e-200000`,
/// which the lexer refuses with [`LexErrorKind::NumberTooLarge`]) is too large, not an internal
/// error; any other parse failure is.
fn parse_printed(text: &str) -> Result<Expr, EngineError> {
    parse_canonical(text)
        .map(hoist_sign)
        .map_err(|e| match e.kind {
            ParseErrorKind::Lex(LexErrorKind::NumberTooLarge) => {
                let max = Decimal::MAX_EXP10;
                EngineError::TooLarge(text!(
                    "msg-engine-power-of-ten",
                    "the result needs a power of ten beyond ±{max}",
                    max
                ))
            }
            _ => EngineError::Internal(format!("symplex's decimal {text:?} does not parse: {e:?}")),
        })
}

/// A product whose first factor is a negation becomes the negation of the product: the
/// canonical parse reads the printed `-0.866025*i` as `(-0.866025)*i`, which a sum would print
/// as `x + (-0.866025*i)`; as `-(0.866025*i)` it prints as `x - 0.866025*i`.
fn hoist_sign(expr: Expr) -> Expr {
    match expr {
        Expr::Node(Head::Mul, mut factors) => match factors.first() {
            Some(Expr::Node(Head::Neg, inner)) if inner.len() == 1 => {
                let Expr::Node(_, mut inner) = factors.remove(0) else {
                    unreachable!("the first factor is a negation");
                };
                factors.insert(0, inner.remove(0));
                Expr::Node(Head::Neg, vec![Expr::Node(Head::Mul, factors)])
            }
            _ => Expr::Node(Head::Mul, factors),
        },
        other => other,
    }
}

/// The outcome of simplifying a subterm whose decimal evaluation failed (see
/// [`decimal_value`]).
enum FailedSimplify {
    /// An infinite or undefined value (`zoo`, `nan`, `inf`, `-inf`), kept as that value.
    Value(Expr),
    /// A definite integral that diverges with no value, with the warning the simplification
    /// produced.
    DivergentIntegral(Text),
    /// Anything else: the original evaluation error stands.
    Other,
}

/// Simplifies `expr` exactly with the default options (the same pipeline Simplify runs, see
/// [`super::simplify`]) and classifies the result for [`decimal_value`]'s failed evaluation: a
/// divergence warning from the simplification is the divergent case, whatever the result;
/// otherwise an infinite or undefined value is kept as that value; anything else — another
/// result, a failure — gives [`FailedSimplify::Other`], so the caller reports the original
/// evaluation error.
fn failed_simplify(expr: &Expr, settings: &EvalSettings) -> FailedSimplify {
    let Ok((only, warning)) =
        super::simplify::simplify(expr, &SimplifyOptions::default(), settings)
    else {
        return FailedSimplify::Other;
    };
    // The warning is read before the value: in a sum, the infinity of one term absorbs another
    // term that diverges with no value, and only the warning still tells of it.
    if let Some(warning) = warning
        && warning.contains(PLAIN_WARNING)
    {
        return FailedSimplify::DivergentIntegral(warning);
    }
    // `zoo` or `nan`, or an infinite end `inf` / `-inf` (see [`infinity`]).
    if is_undefined_constant(&only) || infinity(&only).is_some() {
        return FailedSimplify::Value(only);
    }
    FailedSimplify::Other
}
