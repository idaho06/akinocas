//! Evaluation of the integer function calls `mod`, `gcd`, `lcm`, `comb` and `perm` on exact
//! numbers.
//!
//! [`eval`] rewrites one call whose children are already evaluated, and [`evaluate`] walks a
//! whole tree bottom-up with it: Simplify's walk calls [`eval`] on every node (see
//! [`super::simplify`]), the other operations call [`evaluate`] on their expression (see
//! [`crate::engine`]). Invariants: an argument with a `Sym` leaf anywhere — a constant such
//! as `pi` included — is never reduced, so a symbolic call never starts a simplification;
//! an argument that does not reduce to an exact number, a non-integer where an integer is
//! required and a wrong argument count leave the call unchanged; the pass is infallible. `mod`
//! is the floor modulo (the sign of the divisor, `mod(a, 0) = a`), `gcd` and `lcm` are never
//! negative, `comb` is the generalised binomial coefficient: `0` for a negative `k`, `0`
//! for `k > n` when `n` is a non-negative integer whatever the size of `k`, and unevaluated
//! when the number of factors multiplied exceeds [`MAX_COMB_K`], and `perm(n, k)` is the
//! number of permutations `n!/(n-k)!`: `0` for `k > n` when `n ≥ 0` without computing
//! anything, unevaluated for a `k` beyond [`MAX_COMB_K`] and for a negative argument.

use std::borrow::Cow;

use acas_engine::EvalSettings;
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::lists::reduce_number;
use super::simplify::{has_symbol, rational_literal};

/// The largest number of factors a `comb` call multiplies — the smaller of `k` and `n - k`
/// for a non-negative integer `n`, `k` otherwise; a call needing more stays unevaluated.
/// `perm` caps its `k` at the same bound.
const MAX_COMB_K: u64 = 1000;

/// Replaces every evaluable integer call of `expr` by its value, walking bottom-up (children
/// first); every other node keeps its shape with its children evaluated. `None` when no call
/// was evaluable, so the caller keeps `expr` as it is instead of rebuilding it.
pub(crate) fn evaluate(expr: &Expr, settings: &EvalSettings) -> Option<Expr> {
    match walk(expr, settings) {
        Cow::Owned(expr) => Some(expr),
        Cow::Borrowed(_) => None,
    }
}

/// The recursive worker of [`evaluate`]: a node whose subtree no call rewrote is borrowed, so
/// only the path down to a rewritten call is rebuilt.
fn walk<'a>(expr: &'a Expr, settings: &EvalSettings) -> Cow<'a, Expr> {
    let Expr::Node(head, children) = expr else {
        return Cow::Borrowed(expr);
    };
    let walked: Vec<_> = children.iter().map(|child| walk(child, settings)).collect();
    if walked.iter().any(|child| matches!(child, Cow::Owned(_))) {
        let node = Expr::Node(
            head.clone(),
            walked.into_iter().map(Cow::into_owned).collect(),
        );
        let value = eval(&node, settings);
        Cow::Owned(value.unwrap_or(node))
    } else {
        match eval(expr, settings) {
            Some(value) => Cow::Owned(value),
            None => Cow::Borrowed(expr),
        }
    }
}

/// Evaluates one `mod`, `gcd`, `lcm`, `comb` or `perm` node of `expr` — its children are already
/// evaluated — to its exact value; `None` for every other node and every call whose arguments
/// do not fit its function's form. Infallible: a call that cannot be evaluated is not an error.
pub(crate) fn eval(expr: &Expr, settings: &EvalSettings) -> Option<Expr> {
    match expr {
        Expr::Node(Head::Fn(name), children) => {
            evaluator(name.as_str()).and_then(|eval_call| eval_call(children, settings))
        }
        _ => None,
    }
}

/// An integer call evaluator: the value of a `mod`/`gcd`/`lcm`/`comb`/`perm` call of already
/// evaluated children, or `None` when the arguments do not fit.
type EvalCall = fn(&[Expr], &EvalSettings) -> Option<Expr>;

/// The evaluator of an integer function call, by name: `None` for any other name.
fn evaluator(name: &str) -> Option<EvalCall> {
    Some(match name {
        "mod" => eval_mod,
        "gcd" => eval_gcd,
        "lcm" => eval_lcm,
        "comb" => eval_comb,
        "perm" => eval_perm,
        _ => return None,
    })
}

// ---------------------------------------------------------------- mod

/// `mod(a, b)` with two integer arguments: the floor modulo, the remainder carrying the sign
/// of `b`, and `mod(a, 0) = a`. `None` for any other shape, so the call stays as typed.
fn eval_mod(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    let numbers = integers(children, settings)?;
    let [a, b] = numbers.as_slice() else {
        return None;
    };
    Some(int_literal(floor_mod(a, b)))
}

// ---------------------------------------------------------------- gcd and lcm

/// `gcd(a, b, …)` with two or more integer arguments: the greatest common divisor of all of
/// them, never negative. `None` for any other shape, so the call stays as typed.
fn eval_gcd(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    eval_n_ary(children, settings, gcd)
}

/// `lcm(a, b, …)` with two or more integer arguments: the least common multiple of all of
/// them, never negative. `None` for any other shape, so the call stays as typed.
fn eval_lcm(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    eval_n_ary(children, settings, lcm)
}

/// The n-ary integer call with two or more integer arguments: `combine` folded over them from
/// the first. `None` for any other shape, so the call stays as typed.
fn eval_n_ary(
    children: &[Expr],
    settings: &EvalSettings,
    combine: fn(&BigInt, &BigInt) -> BigInt,
) -> Option<Expr> {
    let numbers = integers(children, settings)?;
    let (first, rest) = numbers.split_first()?;
    if rest.is_empty() {
        return None;
    }
    let mut acc = first.clone();
    for number in rest {
        acc = combine(&acc, number);
    }
    Some(int_literal(acc))
}

// ---------------------------------------------------------------- comb

/// `comb(n, k)` with `n` an exact rational and `k` an integer: the generalised binomial
/// coefficient `n(n-1)…(n-k+1)/k!` for `k ≥ 0`, `0` for `k < 0`, and for a non-negative
/// integer `n` with `k > n` also `0`, without computing anything and whatever the size of
/// `k`; a call whose factor count — the smaller of `k` and `n - k` for a non-negative
/// integer `n`, `k` otherwise — exceeds [`MAX_COMB_K`] gives `None`, so the call stays
/// unevaluated. `None` for any other shape as well.
fn eval_comb(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    let numbers = reduce_numbers(children, settings)?;
    let [n, k] = numbers.as_slice() else {
        return None;
    };
    if !k.is_integer() {
        return None;
    }
    let k_int = k.numer();
    if k_int.sign() == Sign::Minus {
        return Some(int_literal(BigInt::ZERO));
    }
    // A non-negative integer n: the coefficient is symmetric in k and n - k, so the loop runs
    // over the smaller of the two.
    let n_nonneg_integer = n.is_integer() && n.numer().sign() != Sign::Minus;
    if n_nonneg_integer && k_int > n.numer() {
        return Some(int_literal(BigInt::ZERO));
    }
    let steps = if n_nonneg_integer {
        k_int.clone().min(n.numer() - k_int)
    } else {
        k_int.clone()
    };
    let steps = k_within_cap(&steps)?;
    Some(rational_literal(&binomial(n, steps)))
}

/// The generalised binomial coefficient `comb(n, k)` for a non-negative `k` as an exact
/// rational: `n(n-1)…(n-k+1)/k!`, accumulated as one numerator and one denominator and
/// normalized once at the end, so no gcd runs per step.
fn binomial(n: &BigRational, k: u64) -> BigRational {
    let mut numer = BigInt::ONE;
    let mut denom = BigInt::ONE;
    for i in 1..=k {
        let term = n - BigRational::from_integer(BigInt::from(i - 1));
        numer *= term.numer();
        denom *= term.denom() * BigInt::from(i);
    }
    BigRational::new(numer, denom)
}

// ---------------------------------------------------------------- perm

/// `perm(n, k)` with two integer arguments: the number of permutations of `n` things taken `k`
/// at a time, `n·(n-1)…(n-k+1)`. For a non-negative `n` with `k > n` the value is `0`, computed
/// without anything; a negative `n` or `k` and a `k` beyond [`MAX_COMB_K`] give `None`, so the
/// call stays as typed. `None` for any other shape as well.
fn eval_perm(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    let numbers = integers(children, settings)?;
    let [n, k] = numbers.as_slice() else {
        return None;
    };
    if n.sign() == Sign::Minus || k.sign() == Sign::Minus {
        return None;
    }
    if k > n {
        return Some(int_literal(BigInt::ZERO));
    }
    let k = k_within_cap(k)?;
    // One factor per step: n·(n-1)…(n-k+1), exactly k factors.
    let mut acc = BigInt::ONE;
    for i in 0..k {
        acc *= n - BigInt::from(i);
    }
    Some(int_literal(acc))
}

// ---------------------------------------------------------------- helpers

/// A call's factor count — the step count of `comb`, the `k` of `perm` — as a `u64` when it
/// fits and stays within [`MAX_COMB_K`]; `None` beyond the cap, so the call stays unevaluated.
fn k_within_cap(k: &BigInt) -> Option<u64> {
    let k = u64::try_from(k).ok()?;
    (k <= MAX_COMB_K).then_some(k)
}

/// The arguments of an integer call as exact numbers: no argument may have a `Sym` leaf (a
/// constant such as `pi` included), so a symbolic call never starts a simplification, and
/// every argument must reduce to an exact number (see [`reduce_number`], which reads a literal
/// and otherwise simplifies, so `2^10` reduces to 1024). `None` for anything else, so the
/// call stays as typed.
fn reduce_numbers(children: &[Expr], settings: &EvalSettings) -> Option<Vec<BigRational>> {
    if children.iter().any(has_symbol) {
        return None;
    }
    children
        .iter()
        .map(|child| reduce_number(child, settings))
        .collect()
}

/// [`reduce_numbers`] with every argument additionally required to be an integer.
fn integers(children: &[Expr], settings: &EvalSettings) -> Option<Vec<BigInt>> {
    reduce_numbers(children, settings)?
        .iter()
        .map(|value| value.is_integer().then(|| value.numer().clone()))
        .collect()
}

/// The floor modulo `a mod b`: the remainder carrying the sign of `b`; `a` itself when `b` is
/// zero.
fn floor_mod(a: &BigInt, b: &BigInt) -> BigInt {
    if b.sign() == Sign::NoSign {
        return a.clone();
    }
    let r = a % b;
    if r.sign() != Sign::NoSign && r.sign() != b.sign() {
        r + b
    } else {
        r
    }
}

/// The greatest common divisor of `a` and `b`, never negative (Euclid's algorithm on the
/// magnitudes).
pub(crate) fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
    let mut a = abs(a);
    let mut b = abs(b);
    while b.sign() != Sign::NoSign {
        let r = a % &b;
        a = b;
        b = r;
    }
    a
}

/// The least common multiple of `a` and `b`, never negative; `0` when either is `0`.
pub(crate) fn lcm(a: &BigInt, b: &BigInt) -> BigInt {
    if a.sign() == Sign::NoSign || b.sign() == Sign::NoSign {
        BigInt::ZERO
    } else {
        // Dividing before multiplying keeps the intermediate at the size of the arguments.
        abs(a) / gcd(a, b) * abs(b)
    }
}

fn abs(n: &BigInt) -> BigInt {
    if n.sign() == Sign::Minus {
        -n
    } else {
        n.clone()
    }
}

/// An integer as the literal expression of its exact value (see [`rational_literal`]).
fn int_literal(n: BigInt) -> Expr {
    rational_literal(&BigRational::from_integer(n))
}
