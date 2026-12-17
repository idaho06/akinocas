//! Approximate: the Approximate operation, and the precision pass ([`apply_precision`]) the
//! engine applies to the results of the other operations for the session's precision mode.

use acas_engine::{
    Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind, Precision,
    SimplifyOptions,
};
use acas_expr::lexer::LexErrorKind;
use acas_expr::{Decimal, Expr, Head, ParseErrorKind, parse_canonical, print_canonical};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::prelude::Ex;

use super::simplify::rational_literal;
use crate::context::{declared_context, has_free_variable, math, to_ex};
use crate::present::infinity;

/// What Approximate adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Approximate)]
}

/// Approximates `expr` to `digits` significant digits. A relation is approximated side by
/// side and keeps the head the user typed; any other expression is walked whole (see
/// [`walk`]). The result is the one expression with every maximal numeric subterm that is not
/// an integer replaced by its decimal value.
pub(crate) fn run(expr: &Expr, digits: u32, settings: &EvalSettings) -> EngineResponse {
    let result = super::per_side(expr, |e| walk(e, Value::Decimal, digits, settings))?;
    Ok(EngineOutput {
        results: vec![result],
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

/// One result of the precision pass. A result that is one number as a whole (see
/// [`is_whole_number`]) is valued as that one number, its decimal cut to the leading
/// `digits` significant digits of the value (see [`whole_number_value`]); any other result
/// is walked subterm by subterm like [`run`] walks its expression (see [`walk`]), a
/// relation side by side, see [`super::per_side`].
fn precision_result(
    result: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    if is_whole_number(result) {
        whole_number_value(result, value, digits, settings)
    } else {
        super::per_side(result, |expr| walk(expr, value, digits, settings))
    }
}

/// Whether `expr` is one number as a whole — no free variable, not an integer, and not a
/// relation or a collection, which the pass maps over part by part instead: the Simplify
/// result of `sin(1)` is one number, the result of a count-less `iterates` is a vector of
/// them.
fn is_whole_number(expr: &Expr) -> bool {
    if is_integer(expr) || !is_numeric(expr) {
        return false;
    }
    !matches!(
        expr,
        Expr::Node(head, _)
            if head.is_relation()
                || matches!(head, Head::Chain(_) | Head::Vector | Head::Matrix)
    )
}

/// The value of a result that is one number as a whole: like [`subterm_value`], but the
/// decimal is cut to the leading digits of the value (see [`Rounding::Truncate`]), so
/// `sin(1)` at 6 digits is `0.84147` where rounding gives `0.841471`.
fn whole_number_value(
    expr: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    subterm_value(expr, value, Rounding::Truncate, digits, settings)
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
/// exact, and anything else keeps its shape with its children walked, so a sum keeps its order
/// and nothing is reordered or re-simplified.
fn walk(
    expr: &Expr,
    value: Value,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    match walk_node(expr, value, digits, settings)? {
        Walked::Integer(expr) | Walked::Rewritten(expr) => Ok(expr),
        Walked::Numeric => subterm_value(expr, value, Rounding::Round, digits, settings),
    }
}

/// The value of one maximal numeric subterm under `value`.
fn subterm_value(
    expr: &Expr,
    value: Value,
    rounding: Rounding,
    digits: u32,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    match value {
        Value::Decimal => decimal_value(expr, digits, settings, rounding),
        Value::Mixed => mixed_value(expr, digits, settings, rounding),
    }
}

/// The value of one maximal numeric subterm under `Precision::Mixed`. An exact rational is
/// left as it is (`1/3` stays `1/3`). A complex number whose real part is rational keeps that
/// part exact and approximates the imaginary one, so a root of `x^2 - 5x + 7 = 0` becomes
/// `5/2 - 0.866025*i`. A product, quotient or negation is rebuilt operand by operand, so a
/// rational operand stays exact beside a decimal one (`3*sqrt(2)` → `3*1.41421`). Any other
/// number is approximated as a whole (see [`decimal_value`]), so a sum of a rational and a real
/// irrational (`1/3 + sqrt(2)`) becomes `1.74755`.
fn mixed_value(
    expr: &Expr,
    digits: u32,
    settings: &EvalSettings,
    rounding: Rounding,
) -> Result<Expr, EngineError> {
    let ctx = declared_context(expr, settings)?;
    let value = to_ex(&ctx, expr, settings)?.eval();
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
    match expr {
        Expr::Node(head @ (Head::Mul | Head::Div | Head::Neg), children) => {
            let children = children
                .iter()
                .map(|child| mixed_value(child, digits, settings, rounding))
                .collect::<Result<Vec<_>, EngineError>>()?;
            Ok(Expr::Node(head.clone(), children))
        }
        _ => decimal_value(expr, digits, settings, rounding),
    }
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

/// The pass behind [`walk`], a single bottom-up traversal: every node learns from its children
/// whether it is numeric (no child is non-numeric), so no subtree is walked twice. A numeric
/// subterm is evaluated exactly once — as a whole, by its nearest non-numeric ancestor (or by
/// [`walk`] at the root) — the same maximal numeric subterms a top-down walk evaluates.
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
                        Walked::Numeric => {
                            subterm_value(child, value, Rounding::Round, digits, settings)
                        }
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

/// How the decimal of one numeric subterm is read: rounded to `digits` significant digits,
/// or read a few digits beyond them and then cut back to the leading digits of the value.
#[derive(Clone, Copy)]
enum Rounding {
    Round,
    Truncate,
}

/// The digits beyond `digits` a [`Rounding::Truncate`] read goes before the cut, so the
/// kept digits are the leading digits of the value itself, not of a shorter rounding of it.
const TRUNCATION_GUARD: u32 = 10;

/// The decimal value of one numeric subterm in a fresh symplex context with the subterm's
/// free variables declared (see [`declared_context`]): the subterm alone is converted with
/// trig arguments in radians (see [`to_ex`]), then evaluated to `digits` significant
/// digits, correctly rounded by symplex, with no padding (`1/8` → `0.125`) — or, under
/// [`Rounding::Truncate`], read past `digits` and cut back to them (see [`truncate_decimal`]).
/// An infinite or undefined value (`1/0`, `0/0`, `inf`) has no finite decimal form, so
/// `eval_decimal` fails on it: the subterm is then simplified exactly (see [`exact_value`])
/// and kept as that value (`zoo`, `nan`, `inf`, `-inf`); any other evaluation failure is a
/// math error. The printed text is parsed back (see [`parse_printed`]).
fn decimal_value(
    expr: &Expr,
    digits: u32,
    settings: &EvalSettings,
    rounding: Rounding,
) -> Result<Expr, EngineError> {
    let ctx = declared_context(expr, settings)?;
    let ex = to_ex(&ctx, expr, settings)?;
    let read = match rounding {
        Rounding::Round => digits,
        Rounding::Truncate => digits + TRUNCATION_GUARD,
    };
    let text = match ex.eval_decimal(read) {
        Ok(text) => text,
        Err(e) => return exact_value(expr, settings).ok_or_else(|| math(e)),
    };
    let value = parse_printed(&text)?;
    Ok(match rounding {
        Rounding::Round => value,
        Rounding::Truncate => truncate_decimal(&value, digits),
    })
}

/// Cuts a parsed decimal literal to `digits` significant digits, dropping the trailing zeros
/// the cut can leave (`0.841470` at 6 digits becomes `0.84147`): the leading digits of the
/// value, where rounding would carry into the last kept one (`0.841471`). A literal that is
/// not a decimal — an integer — stays as it is.
fn truncate_decimal(expr: &Expr, digits: u32) -> Expr {
    match expr {
        Expr::Decimal(d) => {
            let d = cut_decimal(d, digits);
            if d.exp10 >= 0 {
                Expr::Int(d.mantissa * BigInt::from(10).pow(d.exp10 as u32))
            } else {
                Expr::Decimal(d)
            }
        }
        Expr::Node(Head::Neg, children) => Expr::Node(
            Head::Neg,
            children
                .iter()
                .map(|child| truncate_decimal(child, digits))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `d` cut to `digits` significant digits with its trailing zeros dropped.
fn cut_decimal(d: &Decimal, digits: u32) -> Decimal {
    let ten = BigInt::from(10);
    let mut mantissa = d.mantissa.clone();
    let mut exp10 = d.exp10;
    let digits_of = mantissa.magnitude().to_string().len() as i64;
    let excess = digits_of - i64::from(digits.max(1));
    if excess > 0 {
        mantissa /= ten.pow(excess as u32);
        exp10 += excess as i32;
    }
    while exp10 < 0 && mantissa.sign() != Sign::NoSign && &mantissa % &ten == BigInt::from(0) {
        mantissa /= &ten;
        exp10 += 1;
    }
    Decimal { mantissa, exp10 }
}

/// Parses the canonical text of a value symplex printed as a decimal. A result whose power of
/// ten is past the decimal cap ([`Decimal::MAX_EXP10`] — symplex prints it as e.g. `1e-200000`,
/// which the lexer refuses with [`LexErrorKind::NumberTooLarge`]) is too large, not an internal
/// error; any other parse failure is.
fn parse_printed(text: &str) -> Result<Expr, EngineError> {
    parse_canonical(text).map_err(|e| match e.kind {
        ParseErrorKind::Lex(LexErrorKind::NumberTooLarge) => EngineError::TooLarge(format!(
            "the result needs a power of ten beyond ±{}",
            Decimal::MAX_EXP10
        )),
        _ => EngineError::Internal(format!("symplex's decimal {text:?} does not parse: {e:?}")),
    })
}

/// The exact value of a numeric subterm that has no finite decimal form, when that value is
/// infinite or undefined: the subterm simplified exactly with the default options (the same
/// pipeline Simplify runs, see [`super::simplify`]), kept as it is when it is `zoo`, `nan`,
/// `inf` or `-inf`. `None` for any other result or any failure, so the caller reports the
/// original evaluation error.
fn exact_value(expr: &Expr, settings: &EvalSettings) -> Option<Expr> {
    let output = super::simplify::run(expr, &SimplifyOptions::default(), settings).ok()?;
    let [only]: [Expr; 1] = output.results.try_into().ok()?;
    // `zoo` or `nan`, or an infinite end `inf` / `-inf` (see [`infinity`]).
    let infinite_or_undefined = matches!(&only, Expr::Sym(name) if matches!(name.as_str(), "zoo" | "nan"))
        || infinity(&only).is_some();
    infinite_or_undefined.then_some(only)
}
