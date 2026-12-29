//! The rectangular form of complex powers, quotients and of `abs` of a complex expression.
//!
//! An integer power of a number is evaluated exactly: of rational real and imaginary parts by
//! rational arithmetic, and of a number built from rationals, `i` and roots of rationals by
//! repeated squaring, each product expanded. The engine alone keeps such a power unexpanded
//! past a small exponent. A nested radical keeps its power, because its expansion grows without
//! reducing. A quotient
//! (or a negative integer power) whose denominator contains the imaginary unit `i` and is not
//! provably real becomes `re + im*i`, and `abs` of such an expression becomes
//! `sqrt(re^2 + im^2)`, so no complex denominator is left.

use std::collections::BTreeMap;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{add, div, int, mul, pow, sym};
use acas_expr::names::COMPLEX_PART_FUNCTIONS;
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::context::Context;
use symplex::prelude::Ex;

use super::simplify::{numeric_value, rational_literal};
use crate::context::{declared_context, free_names, from_ex, to_ex};
use crate::present::contains_sym;

/// Rewrites `expr` bottom-up: every integer power of a complex number is evaluated, every
/// quotient (or negative integer power) whose denominator contains `i` and is not provably real
/// becomes `re + im*i`, and every `abs` of such an expression becomes `sqrt(re^2 + im^2)`. An
/// expression without `i` only has its positive integer powers of numbers evaluated.
pub(crate) fn rectangular(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let expr = eval_rational_powers(expr);
    if !contains_sym(&expr, "i") {
        return Ok(expr);
    }
    let ctx = declared_context(&expr, settings)?;
    walk(&expr, &ctx)
}

/// Walks `expr` bottom-up (children first), rewriting every target node (see [`target`]).
fn walk(expr: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    expr.try_map_bottom_up(|node| match node {
        Expr::Node(..) => rewrite(&node, ctx),
        leaf => Ok(leaf),
    })
}

/// What a node is rewritten as, with the arguments the rewrite needs: a quotient (or a negative
/// integer power) as its `(numerator, denominator)`, an `abs` as its single argument.
enum Target {
    Quotient(Expr, Expr),
    Abs(Expr),
}

/// Rewrites one walked node when it is a target (see [`target`]); any other node is returned
/// unchanged.
fn rewrite(node: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    if let Some(power) = surd_power(node) {
        return evaluate_surd_power(&power, ctx);
    }
    match target(node) {
        Some(Target::Quotient(numer, denom)) => quotient(node, &numer, &denom, ctx),
        Some(Target::Abs(arg)) => abs_rectangular(node, &arg, ctx),
        None => Ok(node.clone()),
    }
}

/// The rewrite target of `node`, if any: a `Div` whose denominator contains `i`, a `Pow` with a
/// negative integer exponent whose base contains `i` (read as `1 / base^(-exp)`), or a
/// one-argument `abs` whose argument contains `i`.
fn target(node: &Expr) -> Option<Target> {
    match node {
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [numer, denom] if contains_sym(denom, "i") => {
                Some(Target::Quotient(numer.clone(), denom.clone()))
            }
            _ => None,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] if contains_sym(base, "i") => {
                positive_exponent(exp).map(|e| Target::Quotient(int(1), pow(base.clone(), e)))
            }
            _ => None,
        },
        Expr::Node(Head::Fn(name), children) => match children.as_slice() {
            [arg] if name.as_str() == "abs" && contains_sym(arg, "i") => {
                Some(Target::Abs(arg.clone()))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The positive exponent `-exp` of a negative integer exponent `exp` — an `Int` below zero or
/// a `Neg` around a positive integer — or `None` for anything else.
fn positive_exponent(exp: &Expr) -> Option<Expr> {
    match exp {
        Expr::Int(n) if n.sign() == Sign::Minus => Some(Expr::Int(-n)),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [Expr::Int(n)] if n.sign() == Sign::Plus => Some(Expr::Int(n.clone())),
            _ => None,
        },
        _ => None,
    }
}

/// The simplified real and imaginary parts of a value, as symplex values and as ASTs.
pub(crate) struct Parts {
    /// The real part as a symplex value.
    pub(crate) re: Ex,
    /// The imaginary part as a symplex value.
    pub(crate) im: Ex,
    /// The real part as an AST.
    pub(crate) re_expr: Expr,
    /// The imaginary part as an AST.
    pub(crate) im_expr: Expr,
}

/// The simplified real and imaginary parts of `ex`, each also converted back to an AST;
/// `None` when a part still holds a complex-part call, i.e. a variable that is not real.
pub(crate) fn real_imag_parts(ex: &Ex) -> Result<Option<Parts>, EngineError> {
    let (re, im) = ex.as_real_imag();
    let re = re.simplify();
    let im = im.simplify();
    let re_expr = from_ex(&re)?;
    let im_expr = from_ex(&im)?;
    if has_part_call(&re_expr) || has_part_call(&im_expr) {
        return Ok(None);
    }
    Ok(Some(Parts {
        re,
        im,
        re_expr,
        im_expr,
    }))
}

/// The rectangular form `re + im*i` of a quotient target. The node is converted in `ctx` (see
/// [`to_ex`]) and split into its parts (see [`real_imag_parts`]). A denominator that is
/// provably real leaves the node alone; a part that still holds a complex-part call falls back
/// to the conjugate rationalization `(n*conj(d))/(d*conj(d))` when the denominator is a number,
/// and leaves the node alone otherwise.
fn quotient(node: &Expr, numer: &Expr, denom: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    let denom_ex = to_ex(ctx, denom)?;
    if denom_ex.is_real_valued() == Some(true) {
        return Ok(node.clone());
    }
    let Some(parts) = real_imag_parts(&to_ex(ctx, node)?)? else {
        if free_names(denom).is_empty() {
            let numer_ex = to_ex(ctx, numer)?;
            let conj = denom_ex.conjugate();
            let top = (&numer_ex * &conj).expand();
            let bottom = (&denom_ex * &conj).simplify();
            return from_ex(&(&top / &bottom));
        }
        return Ok(node.clone());
    };
    Ok(rectangular_sum(&parts))
}

/// The AST of `re + im*i` from `parts`, dropping a zero part.
pub(crate) fn rectangular_sum(parts: &Parts) -> Expr {
    let re_zero = parts.re.is_zero() == Some(true);
    let im_zero = parts.im.is_zero() == Some(true);
    match (re_zero, im_zero) {
        (true, true) => int(0),
        (true, false) => im_term(&parts.im_expr),
        (false, true) => parts.re_expr.clone(),
        (false, false) => add(vec![parts.re_expr.clone(), im_term(&parts.im_expr)]),
    }
}

/// The AST of the imaginary term `im*i`.
fn im_term(im_expr: &Expr) -> Expr {
    mul(vec![im_expr.clone(), sym("i")])
}

/// `sqrt(re^2 + im^2)` of an `abs` target: the argument converted in `ctx` (see [`to_ex`])
/// and split into its parts (see [`real_imag_parts`]). A provably real argument, or a part
/// that still holds a complex-part call, leaves the node unchanged.
fn abs_rectangular(node: &Expr, arg: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    let arg_ex = to_ex(ctx, arg)?;
    if arg_ex.is_real_valued() == Some(true) {
        return Ok(node.clone());
    }
    let Some(parts) = real_imag_parts(&arg_ex)? else {
        return Ok(node.clone());
    };
    let sum = &(&parts.re * &parts.re) + &(&parts.im * &parts.im);
    from_ex(&sum.sqrt().simplify())
}

/// Whether `expr` contains a call of one of the complex-part functions
/// ([`COMPLEX_PART_FUNCTIONS`]) anywhere below, inside a function argument included — a
/// real/imaginary part that is not determined.
pub(crate) fn has_part_call(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _) if COMPLEX_PART_FUNCTIONS.contains(&name.as_str()))
    })
}

// ---------------------------------------------------------------- powers of complex numbers

/// The largest exponent of a complex power that is evaluated exactly.
const MAX_COMPLEX_POWER: u64 = 1000;

/// Evaluates every `Pow` node whose base is a numeric complex number and whose exponent is a
/// positive integer of at most [`MAX_COMPLEX_POWER`], bottom-up, with exact rational complex
/// arithmetic: `(1 + i)^5` → `-4 - 4*i`. Anything else keeps its node.
fn eval_rational_powers(expr: &Expr) -> Expr {
    expr.map_bottom_up(|node| {
        // Only a `Pow` node is evaluated — as the complex value `complex_value` computes
        // for it — any other node keeps its shape.
        if let Expr::Node(Head::Pow, _) = &node
            && let Some((re, im)) = complex_value(&node)
        {
            return complex_expr(re, im);
        }
        node
    })
}

/// The exponent of a numeric complex power as a `u64`: a positive integer of at most
/// [`MAX_COMPLEX_POWER`]; `None` for anything else.
fn complex_exponent(exp: &Expr) -> Option<u64> {
    let exp = numeric_value(exp)?;
    if !exp.is_integer() || exp.numer().sign() != Sign::Plus {
        return None;
    }
    let n = u64::try_from(exp.numer()).ok()?;
    (n <= MAX_COMPLEX_POWER).then_some(n)
}

/// The exact value of a numeric complex expression as `(re, im)`: a number literal (its real
/// value, see [`numeric_value`]), the imaginary unit `i`, and `Neg`, `Add`, `Mul`, `Div` and
/// positive integer powers of those. `None` for anything else — a free variable, `pi`, `e`,
/// `inf`, `zoo`, `nan`, a function call, a non-integer power — so those expressions keep their
/// nodes.
fn complex_value(expr: &Expr) -> Option<(BigRational, BigRational)> {
    let zero = || BigRational::from_integer(BigInt::from(0));
    let one = || BigRational::from_integer(BigInt::from(1));
    if let Some(re) = numeric_value(expr) {
        return Some((re, zero()));
    }
    match expr {
        Expr::Sym(name) if name.as_str() == "i" => Some((zero(), one())),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [inner] => complex_value(inner).map(|(re, im)| (-re, -im)),
            _ => None,
        },
        Expr::Node(Head::Add, terms) => {
            terms
                .iter()
                .map(complex_value)
                .try_fold((zero(), zero()), |(ar, ai), v| {
                    let (re, im) = v?;
                    Some((ar + re, ai + im))
                })
        }
        Expr::Node(Head::Mul, factors) => {
            factors
                .iter()
                .map(complex_value)
                .try_fold((one(), zero()), |(ar, ai), v| {
                    let (re, im) = v?;
                    Some(complex_mul(&ar, &ai, &re, &im))
                })
        }
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [a, b] => {
                let (ar, ai) = complex_value(a)?;
                let (br, bi) = complex_value(b)?;
                let denom = &br * &br + &bi * &bi;
                if denom.numer().sign() == Sign::NoSign {
                    None
                } else {
                    Some((
                        (&ar * &br + &ai * &bi) / &denom,
                        (&ai * &br - &ar * &bi) / &denom,
                    ))
                }
            }
            _ => None,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] => {
                let n = complex_exponent(exp)?;
                let (re, im) = complex_value(base)?;
                Some(complex_pow(re, im, n))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The product `(ar + ai·i)·(br + bi·i)`.
fn complex_mul(
    ar: &BigRational,
    ai: &BigRational,
    br: &BigRational,
    bi: &BigRational,
) -> (BigRational, BigRational) {
    (ar * br - ai * bi, ar * bi + ai * br)
}

/// `(re + im·i)^n` for a positive `n` of at most [`MAX_COMPLEX_POWER`], by repeated squaring.
fn complex_pow(re: BigRational, im: BigRational, n: u64) -> (BigRational, BigRational) {
    let mut acc = (
        BigRational::from_integer(BigInt::from(1)),
        BigRational::from_integer(BigInt::from(0)),
    );
    let mut factor = (re, im);
    let mut n = n;
    while n > 0 {
        if n & 1 == 1 {
            acc = complex_mul(&acc.0, &acc.1, &factor.0, &factor.1);
        }
        n >>= 1;
        if n > 0 {
            factor = complex_mul(&factor.0, &factor.1, &factor.0, &factor.1);
        }
    }
    acc
}

/// The expression `re + im·i`, with a zero part dropped: a lone `Int 0` when both are zero.
fn complex_expr(re: BigRational, im: BigRational) -> Expr {
    let real = rational_expr(re);
    let imag = rational_expr(im).map(|coefficient| mul(vec![coefficient, sym("i")]));
    match (real, imag) {
        (Some(real), Some(imag)) => add(vec![real, imag]),
        (Some(real), None) => real,
        (None, Some(imag)) => imag,
        (None, None) => int(0),
    }
}

/// A non-zero rational as a literal expression (see [`rational_literal`]); `None` for zero.
fn rational_expr(q: BigRational) -> Option<Expr> {
    (q.numer().sign() != Sign::NoSign).then(|| rational_literal(&q))
}

// ---------------------------------------------------------------- powers with surds

/// The largest degree over the rationals, as the product of the root indices, of the radicals
/// of a base that is expanded: it bounds the number of terms of the power.
const MAX_SURD_DEGREE: u64 = 16;

/// An integer power of a complex number that holds roots.
struct SurdPower<'a> {
    base: &'a Expr,
    exponent: u64,
    negative: bool,
}

/// `node` as a power [`evaluate_surd_power`] takes: a base with `i`, built from rationals, `i`
/// and roots of rationals of a total degree of at most [`MAX_SURD_DEGREE`], to an integer
/// exponent other than 0 and ±1 and of at most [`MAX_COMPLEX_POWER`] in size.
fn surd_power(node: &Expr) -> Option<SurdPower<'_>> {
    let Expr::Node(Head::Pow, children) = node else {
        return None;
    };
    let [base, exp] = children.as_slice() else {
        return None;
    };
    let negated = positive_exponent(exp);
    let negative = negated.is_some();
    let exponent = complex_exponent(negated.as_ref().unwrap_or(exp))?;
    if exponent < 2 || !contains_sym(base, "i") {
        return None;
    }
    let mut radicals = BTreeMap::new();
    if !collect_radicals(base, &mut radicals) {
        return None;
    }
    let degree = radicals
        .values()
        .try_fold(1u64, |degree, index| degree.checked_mul(*index))?;
    (degree <= MAX_SURD_DEGREE).then_some(SurdPower {
        base,
        exponent,
        negative,
    })
}

/// Whether `expr` is a number built from rationals, `i`, roots of rationals, `+ - * /` and
/// integer powers, with no sum in a denominator; every root's radicand is put in `radicals`
/// with the root's index.
fn collect_radicals(expr: &Expr, radicals: &mut BTreeMap<BigRational, u64>) -> bool {
    if numeric_value(expr).is_some() {
        return true;
    }
    match expr {
        Expr::Sym(name) => name.as_str() == "i",
        Expr::Node(Head::Neg | Head::Add | Head::Mul, children) => children
            .iter()
            .all(|child| collect_radicals(child, radicals)),
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [numer, denom] => {
                is_monomial(denom)
                    && collect_radicals(numer, radicals)
                    && collect_radicals(denom, radicals)
            }
            _ => false,
        },
        Expr::Node(Head::Fn(name), children) => match children.as_slice() {
            [radicand] if name.as_str() == "sqrt" => add_radical(radicand, 2, radicals),
            _ => false,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] => match numeric_value(exp) {
                Some(q) if q.is_integer() => {
                    (q.numer().sign() == Sign::Plus || is_monomial(base))
                        && collect_radicals(base, radicals)
                }
                Some(q) => {
                    u64::try_from(q.denom()).is_ok_and(|index| add_radical(base, index, radicals))
                }
                None => false,
            },
            _ => false,
        },
        _ => false,
    }
}

/// Puts the root of index `index` of `radicand` in `radicals`; `false` when the radicand is no
/// rational number.
fn add_radical(radicand: &Expr, index: u64, radicals: &mut BTreeMap<BigRational, u64>) -> bool {
    let Some(value) = numeric_value(radicand) else {
        return false;
    };
    let known = radicals.entry(value).or_insert(1);
    *known = (*known).max(index);
    true
}

/// Whether `expr` has no sum in it outside a root: dividing by it splits no term.
fn is_monomial(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Add, _) => false,
        Expr::Node(Head::Neg | Head::Mul | Head::Div, children) => children.iter().all(is_monomial),
        Expr::Node(Head::Pow, children) => children.first().is_some_and(is_monomial),
        _ => true,
    }
}

/// The value of `power`, by repeated squaring with each product expanded; a negative exponent
/// gives the rectangular form (see [`quotient`]) of one over the positive power.
fn evaluate_surd_power(power: &SurdPower, ctx: &Context) -> Result<Expr, EngineError> {
    let mut acc = ctx.int(1);
    let mut factor = to_ex(ctx, power.base)?;
    let mut n = power.exponent;
    while n > 0 {
        if n & 1 == 1 {
            acc = (&acc * &factor).expand();
        }
        n >>= 1;
        if n > 0 {
            factor = (&factor * &factor).expand();
        }
    }
    let value = from_ex(&acc)?;
    if !power.negative {
        return Ok(value);
    }
    if !contains_sym(&value, "i") {
        return from_ex(&(&ctx.int(1) / &acc));
    }
    let inverse = div(int(1), value.clone());
    quotient(&inverse, &int(1), &value, ctx)
}
