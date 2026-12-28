//! Evaluation of the integer function calls `mod`, `gcd`, `lcm`, `comb` and `perm` on exact
//! numbers, and of the two-argument `log` on exact powers of its base.
//!
//! [`eval`] rewrites one call whose children are already evaluated, and [`evaluate`] walks a
//! whole tree bottom-up with it: Simplify's walk calls [`eval`] on every node (see
//! [`super::simplify`]), the other operations call [`evaluate`] on their expression (see
//! [`crate::engine`]). Invariants: an argument that holds a variable is never reduced, so a
//! symbolic call never starts a simplification, while one that holds only constants such as
//! `pi` or `e` is reduced — the degree-mode angle conversion writes `pi` into every angle;
//! an argument that does not reduce to an exact number, a non-integer where an integer is
//! required and a wrong argument count leave the call unchanged; the pass is infallible. `mod`
//! is the floor modulo (the sign of the divisor, `mod(a, 0) = a`), `gcd` and `lcm` are never
//! negative, `comb` is the generalised binomial coefficient: `0` for a negative `k`, `0`
//! for `k > n` when `n` is a non-negative integer whatever the size of `k`, and unevaluated
//! when the number of factors multiplied exceeds [`MAX_COMB_K`], and `perm(n, k)` is the
//! falling factorial `n(n-1)…(n-k+1)`: `0` for `k > n` when `n` is a whole number, without computing
//! anything, unevaluated for a `k` beyond [`MAX_COMB_K`], a negative `k` and a negative
//! integer `n` (a negative non-integer `n` still has its falling factorial). `log(x, b)` with
//! two arguments reducing to positive rationals, `b ≠ 1` and `x` an exact power `b^k` of its
//! base, is the exponent `k` — negative when `x` and `b` lie on opposite sides of 1, zero for
//! `x = 1` — found on the reduced numerators and denominators by repeated division, so the
//! work stays bounded by the size of the arguments however close `b` is to 1; `log` is not one
//! of the integer calls [`is_integer_call`] reports, and [`eval`] handles it apart from
//! [`evaluator`].

use std::borrow::Cow;

use acas_engine::EvalSettings;
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::num_integer::Integer;

use super::lists::reduce_number;
use super::simplify::rational_literal;
use crate::context::all_names;

/// The largest number of factors a `comb` or `perm` call multiplies: for `comb`, the smaller
/// of `k` and `n - k` when `n` is a non-negative integer, `k` otherwise; for `perm`, `k`. A
/// call needing more stays unevaluated.
pub(crate) const MAX_COMB_K: u64 = 1000;

/// Replaces every evaluable integer call and every evaluable two-argument `log` of `expr` by
/// its value, walking bottom-up (children first); every other node keeps its shape with its
/// children evaluated. `None` when no call was evaluable, so the caller keeps `expr` as it is
/// instead of rebuilding it.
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

/// Evaluates one `mod`, `gcd`, `lcm`, `comb`, `perm` or two-argument `log` node of `expr` — its
/// children are already evaluated — to its exact value; `None` for every other node and every
/// call whose arguments do not fit its function's form. Infallible: a call that cannot be
/// evaluated is not an error. `log` is dispatched before [`evaluator`], so only a `log` node
/// pays for the reduction of its arguments and [`is_integer_call`] stays unaffected.
pub(crate) fn eval(expr: &Expr, settings: &EvalSettings) -> Option<Expr> {
    match expr {
        Expr::Node(Head::Fn(name), children) => {
            if name.as_str() == "log" {
                eval_log(children, settings)
            } else {
                evaluator(name.as_str()).and_then(|eval_call| eval_call(children, settings))
            }
        }
        _ => None,
    }
}

/// An integer call evaluator: the value of a `mod`/`gcd`/`lcm`/`comb`/`perm` call of already
/// evaluated children, or `None` when the arguments do not fit.
type EvalCall = fn(&[Expr], &EvalSettings) -> Option<Expr>;

/// Whether `name` is one of the integer functions this module evaluates through [`evaluator`]
/// — `mod`, `gcd`, `lcm`, `comb`, `perm`, but not `log`, which [`eval`] handles separately.
pub(crate) fn is_integer_call(name: &str) -> bool {
    evaluator(name).is_some()
}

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
    eval_n_ary(children, settings, Integer::gcd)
}

/// `lcm(a, b, …)` with two or more integer arguments: the least common multiple of all of
/// them, never negative. `None` for any other shape, so the call stays as typed.
fn eval_lcm(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    eval_n_ary(children, settings, Integer::lcm)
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
/// `k`; a call needing more factors than [`MAX_COMB_K`] gives `None`, so the call stays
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
    let steps = within_cap(&steps)?;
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

/// `perm(n, k)` with a whole `k`: the falling factorial `n·(n-1)…(n-k+1)`, for a non-negative
/// integer `n` the number of permutations of `n` things taken `k` at a time, with `0` for
/// `k > n` computed without anything. A negative `k`, a negative integer `n` and a `k` beyond
/// [`MAX_COMB_K`] give `None`, so the call stays as typed. `None` for any other shape as well.
fn eval_perm(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    let numbers = reduce_numbers(children, settings)?;
    let [n, k] = numbers.as_slice() else {
        return None;
    };
    if !k.is_integer() || k.numer().sign() == Sign::Minus {
        return None;
    }
    if n.is_integer() {
        if n.numer().sign() == Sign::Minus {
            return None;
        }
        if k > n {
            return Some(int_literal(BigInt::ZERO));
        }
    }
    let k = within_cap(k.numer())?;
    Some(rational_literal(&falling_factorial(n, k)))
}

/// `n(n-1)…(n-k+1)`, exactly `k` factors, normalized once at the end as in [`binomial`].
fn falling_factorial(n: &BigRational, k: u64) -> BigRational {
    let mut numer = BigInt::ONE;
    for i in 0..k {
        numer *= n.numer() - n.denom() * BigInt::from(i);
    }
    BigRational::new(numer, n.denom().pow(u32::try_from(k).unwrap_or(u32::MAX)))
}

// ---------------------------------------------------------------- log

/// `log(x, b)` with exactly two arguments reducing to positive rationals, `b ≠ 1` and `x` an
/// exact power of `b`: the exponent `k` with `x = b^k`. `None` for any other shape — a wrong
/// argument count, an argument holding a variable or not reducing to a positive rational, a
/// base of 1, an `x` that is no exact power of `b` — so the call stays as typed.
fn eval_log(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    if children.len() != 2 {
        return None;
    }
    let numbers = reduce_numbers(children, settings)?;
    let [x, b] = numbers.as_slice() else {
        return None;
    };
    if x.numer().sign() != Sign::Plus || b.numer().sign() != Sign::Plus || b.numer() == b.denom()
    {
        return None;
    }
    let k = exact_log(x, b)?;
    Some(int_literal(k))
}

/// The exponent `k` with `x = b^k` for positive rationals `x` and `b`, `b ≠ 1`, when `x` is an
/// exact power of `b`; `None` otherwise. With `x = p/q` and `b = r/s` in lowest terms, `k > 0`
/// means `p = r^k` and `q = s^k`, and `k < 0` means `p = s^|k|` and `q = r^|k|` — both sides
/// reduced, since `gcd(r, s) = 1` implies `gcd(r^k, s^k) = 1`. The sign of `k` is fixed by
/// which side of 1 `x` and `b` lie on, and the exponent is then found by repeated division of
/// one numerator or denominator by its base, at most `log2` of that argument in steps, so the
/// work is bounded by the size of the arguments however close `b` is to 1.
fn exact_log(x: &BigRational, b: &BigRational) -> Option<BigInt> {
    let (p, q) = (x.numer(), x.denom());
    let (r, s) = (b.numer(), b.denom());
    if p == q {
        // x = 1 (the fraction is reduced): b^0 = 1 for every base.
        return Some(BigInt::ZERO);
    }
    // k > 0 exactly when x and b lie on the same side of 1. The bases for the numerator and
    // the denominator swap when k < 0, since b^k = (1/b)^|k|.
    let (a, c, negative) = if (r > s) == (p > q) {
        (r, s, false)
    } else {
        (s, r, true)
    };
    // Find k ≥ 1 with p = a^k and q = c^k. Since b ≠ 1, at most one of a and c is 1, and the
    // one above 1 determines k by repeated division.
    let k = if a > &BigInt::ONE {
        let k = power_exponent(p, a)?;
        if k == 0 || !power_matches(q, c, k) {
            return None;
        }
        k
    } else {
        // a = 1, so c > 1: p = 1^k = 1 must hold, and q = c^k determines k.
        if p != &BigInt::ONE {
            return None;
        }
        let k = power_exponent(q, c)?;
        if k == 0 {
            return None;
        }
        k
    };
    let k = BigInt::from(k);
    Some(if negative { -k } else { k })
}

/// Whether `n = base^k` for the given `k ≥ 1`: `base = 1` forces `n = 1` (and `1 = 1^k` holds
/// for every `k`), otherwise `n` must be the `k`-th power of `base` (see [`power_exponent`]).
fn power_matches(n: &BigInt, base: &BigInt, k: u64) -> bool {
    if base == &BigInt::ONE {
        n == &BigInt::ONE
    } else {
        power_exponent(n, base) == Some(k)
    }
}

/// The `k ≥ 0` with `n = base^k`, found by repeated division — at most `log2(n)` steps for
/// `base ≥ 2`, so the work is bounded by the size of `n` — or `None` when `n` is no power of
/// `base`. `base = 1` gives `Some(0)` for `n = 1` and `None` otherwise.
fn power_exponent(n: &BigInt, base: &BigInt) -> Option<u64> {
    if n == &BigInt::ONE {
        return Some(0);
    }
    if base == &BigInt::ONE {
        return None;
    }
    let mut rest = n.clone();
    let mut k: u64 = 0;
    while rest > BigInt::ONE {
        if &rest % base != BigInt::ZERO {
            return None;
        }
        rest /= base;
        k += 1;
    }
    Some(k)
}

// ---------------------------------------------------------------- helpers

/// A call's factor count — the step count of `comb`, the `k` of `perm` — as a `u64` when it
/// fits and stays within [`MAX_COMB_K`]; `None` beyond the cap, so the call stays unevaluated.
fn within_cap(count: &BigInt) -> Option<u64> {
    let count = u64::try_from(count).ok()?;
    (count <= MAX_COMB_K).then_some(count)
}

/// The arguments of an integer call as exact numbers: no argument may hold a variable (a
/// constant is none, see [`all_names`]), so a symbolic call never starts a simplification, and
/// every argument must reduce to an exact number (see [`reduce_number`], which reads a literal
/// and otherwise simplifies, so `2^10` reduces to 1024). `None` for anything else, so the
/// call stays as typed.
fn reduce_numbers(children: &[Expr], settings: &EvalSettings) -> Option<Vec<BigRational>> {
    if children.iter().any(|child| !all_names(child).is_empty()) {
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
/// zero, which `mod_floor` does not accept.
fn floor_mod(a: &BigInt, b: &BigInt) -> BigInt {
    if b.sign() == Sign::NoSign {
        return a.clone();
    }
    a.mod_floor(b)
}

/// An integer as the literal expression of its exact value (see [`rational_literal`]).
fn int_literal(n: BigInt) -> Expr {
    rational_literal(&BigRational::from_integer(n))
}
