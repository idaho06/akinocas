//! Approximate: the Approximate operation, and the precision pass ([`apply_precision`]) the
//! engine applies to the results of the other operations for the session's precision mode.

use acas_engine::{
    Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind, Precision,
    SimplifyOptions,
};
use acas_expr::build::{add, div, func, mul, neg};
use acas_expr::lexer::LexErrorKind;
use acas_expr::{Decimal, Expr, Head, Name, ParseErrorKind, parse_canonical, print_canonical};
use num_bigint::Sign;
use num_rational::BigRational;
use symplex::context::Context;
use symplex::prelude::Ex;

use super::simplify::{numeric_value, rational_literal};
use crate::context::{
    declared_context, has_free_variable, math, radian_settings, to_ex, to_radians,
};
use crate::present::infinity;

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
    super::per_side(expr, |e| walk(e, Value::Decimal, digits, settings))
}

/// An Approximate request's output: [`approximate`]'s one result, no note, no warning.
pub(crate) fn run(expr: &Expr, digits: u32, settings: &EvalSettings) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![approximate(expr, digits, settings)?],
        note: None,
        warning: None,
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
        Precision::Approximate => Value::Decimal,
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

/// How the walk values one maximal numeric subterm: as one decimal (the Approximate command and
/// `Precision::Approximate`), or with the exact rationals kept (`Precision::Mixed`, see
/// [`mixed_value`]).
#[derive(Clone, Copy)]
enum Value {
    Decimal,
    Mixed,
}

/// Walks `expr` in a single bottom-up pass (see [`walk_node`]): a maximal numeric subterm that
/// is not an integer is replaced by its value (see [`subterm_value`]); an integer stays
/// exact, and anything else keeps its shape with its children walked, so a sum keeps its order and nothing is reordered or
/// re-simplified. The shared guard is tested once, here at the root, by
/// [`super::piecewise::map_held`]: the test is existential over the subtree, so a false answer
/// clears every node below and no node below is tested.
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

/// [`walk`]'s pass over a part with nothing held — the whole expression after the root's false
/// test, or a part [`super::piecewise::map_held`] sends to `f`: the part was tested already,
/// so no node below is tested.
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
/// child walked, down to the call itself. Any other failure is reported.
fn subterm_value(
    expr: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let result = match value {
        Value::Decimal => decimal_value(expr, digits, settings),
        Value::Mixed => mixed_value(expr, digits, settings),
    };
    let Err(error) = result else {
        return result;
    };
    match expr {
        Expr::Node(head, children) if holds_integer_call(expr) => {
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
        && let Some(re_value) = re.as_rational()
    {
        return rational_and_decimal_imag(&re_value, &im, digits);
    }
    decimal_value(expr, digits, settings)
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
/// evaluates. It runs only on parts with nothing held (see [`walk`]), so no guard test appears
/// here.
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
        // A binder with no free variable (`int(t, t, 0, 1)`, `sum(1/k, k, 1, 3)`) is a number
        // as a whole: its bound variable is not free, so it is not walked leaf by leaf.
        Expr::Node(head, _) if head.is_binder() && !has_free_variable(expr) => Ok(Walked::Numeric),
        Expr::Node(head, children) => {
            let mut walked = Vec::with_capacity(children.len());
            let mut numeric = true;
            for child in children {
                let child_walked = walk_node(child, value, digits, settings)?;
                numeric &= !matches!(child_walked, Walked::Rewritten(_));
                walked.push(child_walked);
            }
            if numeric {
                // The whole subterm is numeric: the ancestor (or the root) evaluates the
                // original once, so no rewrite is built here.
                Ok(Walked::Numeric)
            } else {
                let children = children
                    .iter()
                    .zip(walked)
                    .map(|(child, child_walked)| match child_walked {
                        Walked::Integer(expr) | Walked::Rewritten(expr) => Ok(expr),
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

/// Whether `expr` holds a `mod`, `gcd`, `lcm`, `comb` or `perm` call (see [`super::integers`]).
fn holds_integer_call(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _)
            if matches!(name.as_str(), "mod" | "gcd" | "lcm" | "comb" | "perm"))
    })
}

/// Converts a numeric subterm to a symplex value (see [`to_ex`]), with every `mod`, `comb` and
/// `perm` call written in a form symplex values for non-integer arguments too (see
/// [`valuable_call`]).
fn to_ex_numeric(ctx: &Context, expr: &Expr) -> Result<Ex, EngineError> {
    to_ex(ctx, &expr.map_bottom_up(valuable_call))
}

/// Whether `expr` is exact arithmetic on number literals: integers joined by sums, products,
/// powers and factorials, and with `fractions` also rationals, decimals and quotients.
fn is_exact(expr: &Expr, fractions: bool) -> bool {
    match expr {
        Expr::Int(_) => true,
        Expr::Rational(_) | Expr::Decimal(_) => fractions,
        Expr::Node(head, children) => {
            let arithmetic = match head {
                Head::Neg | Head::Add | Head::Mul | Head::Pow | Head::Factorial => true,
                Head::Div => fractions,
                _ => false,
            };
            arithmetic && children.iter().all(|child| is_exact(child, fractions))
        }
        _ => false,
    }
}

/// `comb(n, k)` as symplex's `binomial` unless `n` is exact and `k` a whole number, `perm(n, k)`
/// as its `falling_factorial`, and `mod(a, b)` as the floor remainder `a - b*floor(a/b)`, or `a` for a zero `b`. Any other
/// node is returned unchanged.
fn valuable_call(node: Expr) -> Expr {
    let Expr::Node(Head::Fn(name), children) = &node else {
        return node;
    };
    let [a, b] = children.as_slice() else {
        return node;
    };
    match name.as_str() {
        // An exact `n` with a whole `k` is the integer pass's case: what that pass leaves is
        // too large to compute.
        "comb" if !(is_exact(a, true) && is_exact(b, false)) => {
            Expr::Node(Head::Call(Name::new("binomial")), children.clone())
        }
        "perm" => Expr::Node(Head::Call(Name::new("falling_factorial")), children.clone()),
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
/// so `eval_decimal` fails on it: the subterm is then simplified exactly (see [`exact_value`])
/// and kept as that value (`zoo`, `nan`, `inf`, `-inf`); any other evaluation failure is a
/// math error. The printed text is parsed back (see [`parse_printed`]).
fn decimal_value(expr: &Expr, digits: u32, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = declared_context(expr, settings)?;
    let radian = radian_settings(settings);
    let radians = to_radians(expr, settings).into_owned();
    let ex = to_ex_numeric(&ctx, &radians)?;
    let text = match ex.eval_decimal(digits) {
        Ok(text) => text,
        Err(e) => return exact_value(&radians, &radian).ok_or_else(|| math(e)),
    };
    parse_printed(&text)
}

/// Parses the canonical text of a value symplex printed as a decimal. A result whose power of
/// ten is past the decimal cap ([`Decimal::MAX_EXP10`] — symplex prints it as e.g. `1e-200000`,
/// which the lexer refuses with [`LexErrorKind::NumberTooLarge`]) is too large, not an internal
/// error; any other parse failure is.
fn parse_printed(text: &str) -> Result<Expr, EngineError> {
    parse_canonical(text)
        .map(hoist_sign)
        .map_err(|e| match e.kind {
            ParseErrorKind::Lex(LexErrorKind::NumberTooLarge) => EngineError::TooLarge(format!(
                "the result needs a power of ten beyond ±{}",
                Decimal::MAX_EXP10
            )),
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

/// The exact value of a numeric subterm that has no finite decimal form, when that value is
/// infinite or undefined: the subterm simplified exactly with the default options (the same
/// pipeline Simplify runs, see [`super::simplify`]), kept as it is when it is `zoo`, `nan`,
/// `inf` or `-inf`. `None` for any other result or any failure, so the caller reports the
/// original evaluation error.
fn exact_value(expr: &Expr, settings: &EvalSettings) -> Option<Expr> {
    let (only, _) = super::simplify::simplify(expr, &SimplifyOptions::default(), settings).ok()?;
    // `zoo` or `nan`, or an infinite end `inf` / `-inf` (see [`infinity`]).
    let infinite_or_undefined = matches!(&only, Expr::Sym(name) if matches!(name.as_str(), "zoo" | "nan"))
        || infinity(&only).is_some();
    infinite_or_undefined.then_some(only)
}
