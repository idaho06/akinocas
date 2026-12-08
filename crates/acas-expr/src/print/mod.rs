//! Printers: expression tree → text, plus the small helpers both printers share.

use crate::ast::{Expr, Head};
use num_bigint::BigInt;

pub mod canonical;
pub mod latex;
pub mod mathml;

/// A precedence level of printed output, loosest to tightest — the parser's grammar order:
/// relation/define, sum, product, unary sign, power, postfix `!`/`` ` ``, atom. A printer
/// parenthesises an expression whose level is below the level its position requires.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Relation,
    Sum,
    Product,
    Neg,
    Power,
    Postfix,
    Atom,
}

/// The level at which `expr` binds on its own in both printers. A printer with extra forms at
/// a tighter level than here — the LaTeX printer's scientific decimals and `a \bmod b` —
/// overrides this.
pub(crate) fn level_of(expr: &Expr) -> Level {
    match expr {
        Expr::Int(_) | Expr::Decimal(_) | Expr::Sym(_) => Level::Atom,
        // A rational prints as a quotient, so it binds like a `Div`.
        Expr::Rational(_) => Level::Product,
        // A one-argument `transpose` prints postfix (``A` ``, a superscript T), so it binds at
        // postfix level like `!`.
        _ if is_transpose(expr) => Level::Postfix,
        Expr::Node(head, _) => match head {
            Head::Add => Level::Sum,
            Head::Mul | Head::Div => Level::Product,
            Head::Neg => Level::Neg,
            Head::Pow => Level::Power,
            Head::Factorial => Level::Postfix,
            Head::Transpose => todo!("P9.6: postfix level"),
            Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Define => {
                Level::Relation
            }
            Head::Fn(_)
            | Head::Call(_)
            | Head::Opaque(_)
            | Head::Vector
            | Head::Matrix
            | Head::Diff
            | Head::Integral
            | Head::Limit
            | Head::Sum
            | Head::Product
            | Head::Taylor => Level::Atom,
        },
    }
}

/// Whether `expr` is a one-argument `transpose(a)` — Derive's postfix transpose, stored as
/// `transpose(a)`: it prints as ``a` `` in canonical text and as a superscript T in LaTeX and
/// MathML.
pub(crate) fn is_transpose(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Fn(name), children) if name.as_str() == "transpose" && children.len() == 1)
}

/// The level a factor of a `Mul` is written at (C7, ADR 0023): the first factor at product
/// level — unless it is itself a `Mul`, a nested group, which stays parenthesised at power
/// level — and every later factor at power level.
pub(crate) fn factor_level(i: usize, factor: &Expr) -> Level {
    if i == 0 && !matches!(factor, Expr::Node(Head::Mul, _)) {
        Level::Product
    } else {
        Level::Power
    }
}

/// The operand `u` when `term` is a `Neg` of one child — a subtraction term in a sum.
pub(crate) fn neg_operand(term: &Expr) -> Option<&Expr> {
    if let Expr::Node(Head::Neg, children) = term
        && let [u] = children.as_slice()
    {
        Some(u)
    } else {
        None
    }
}

/// Whether `e` is the integer 1 (the default order of `diff`).
pub(crate) fn is_int_one(e: &Expr) -> bool {
    matches!(e, Expr::Int(n) if *n == BigInt::from(1))
}

/// Appends `mantissa · 10^exp10` in decimal-point form for a negative `exp10` (C5, T5): a
/// decimal point inserted `|exp10|` digits from the right — zero-padded so at least one digit
/// stays before the point (`1.50`, `0.0015`, `0.0`).
pub(crate) fn write_decimal_point(out: &mut String, mantissa: &BigInt, exp10: i32) {
    let digits = mantissa.to_string();
    let frac = exp10.unsigned_abs() as usize;
    let (sign, digits) = match digits.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", digits.as_str()),
    };
    out.push_str(sign);
    if digits.len() <= frac {
        out.push_str("0.");
        for _ in digits.len()..frac {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        let point = digits.len() - frac;
        out.push_str(&digits[..point]);
        out.push('.');
        out.push_str(&digits[point..]);
    }
}
