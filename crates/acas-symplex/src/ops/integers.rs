//! Evaluation of the integer function calls `mod`, `gcd`, `lcm` and `comb` on exact numbers.
//!
//! [`eval`] rewrites one call whose children are already evaluated, and [`evaluate`] walks a
//! whole tree bottom-up with it: Simplify's walk calls [`eval`] on every node (see
//! [`super::simplify`]), the other operations call [`evaluate`] on their expression (see
//! [`crate::engine`]). Invariants: an argument with a `Sym` leaf anywhere — a constant such
//! as `pi` included — is never reduced, so a symbolic call never starts a simplification;
//! an argument that does not reduce to an exact number, a non-integer where an integer is
//! required and a wrong argument count leave the call unchanged; the pass is infallible. `mod`
//! is the floor modulo (the sign of the divisor, `mod(a, 0) = a`), `gcd` and `lcm` are never
//! negative, and `comb` is the generalised binomial coefficient: `0` for a negative `k`, `0`
//! for `k > n` when `n` is a non-negative integer whatever the size of `k`, and unevaluated
//! beyond [`MAX_COMB_K`].

use acas_engine::EvalSettings;
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::lists::reduce_number;
use super::simplify::{has_symbol, rational_literal};

/// The largest `k` a `comb` call evaluates: a larger one stays unevaluated.
const MAX_COMB_K: u64 = 1000;

/// The integer function names this pass evaluates.
const FUNCTIONS: &[&str] = &["mod", "gcd", "lcm", "comb"];

/// Replaces every evaluable integer call of `expr` by its value, walking bottom-up (children
/// first); every other node keeps its shape with its children evaluated. An expression with
/// no integer call is returned as it is, without rebuilding it.
pub(crate) fn evaluate(expr: &Expr, settings: &EvalSettings) -> Expr {
    if contains_call(expr) {
        walk(expr, settings)
    } else {
        expr.clone()
    }
}

/// Whether `expr` has a `mod`, `gcd`, `lcm` or `comb` node anywhere.
fn contains_call(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) if FUNCTIONS.contains(&name.as_str()) => true,
        Expr::Node(_, children) => children.iter().any(contains_call),
        _ => false,
    }
}

/// The recursive worker of [`evaluate`].
fn walk(expr: &Expr, settings: &EvalSettings) -> Expr {
    match expr {
        Expr::Node(head, children) => {
            let children = children.iter().map(|child| walk(child, settings)).collect();
            eval(Expr::Node(head.clone(), children), settings)
        }
        leaf => leaf.clone(),
    }
}

/// Evaluates one `mod`, `gcd`, `lcm` or `comb` node of `expr` — its children are already
/// evaluated — to its exact value; every other node, and every call whose arguments do not fit
/// its function's form, is returned unchanged. Infallible: a call that cannot be evaluated is
/// not an error.
pub(crate) fn eval(expr: Expr, settings: &EvalSettings) -> Expr {
    let value = match &expr {
        Expr::Node(Head::Fn(name), children) => match name.as_str() {
            "mod" => eval_mod(children, settings),
            "gcd" => eval_gcd(children, settings),
            "lcm" => eval_lcm(children, settings),
            "comb" => eval_comb(children, settings),
            _ => None,
        },
        _ => None,
    };
    value.unwrap_or(expr)
}

// ---------------------------------------------------------------- mod

/// `mod(a, b)` with two integer arguments: the floor modulo, the remainder carrying the sign
/// of `b`, and `mod(a, 0) = a`. `None` for any other shape, so the call stays as typed.
fn eval_mod(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    let numbers = integers(children, settings)?;
    let [a, b] = numbers.as_slice() else {
        return None;
    };
    let value = BigRational::from_integer(floor_mod(a, b));
    Some(rational_literal(&value))
}

// ---------------------------------------------------------------- gcd and lcm

/// `gcd(a, b, …)` with two or more integer arguments: the greatest common divisor of all of
/// them, never negative. `None` for any other shape, so the call stays as typed.
fn eval_gcd(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    let numbers = integers(children, settings)?;
    if numbers.len() < 2 {
        return None;
    }
    let mut acc = numbers[0].clone();
    for number in &numbers[1..] {
        acc = gcd(&acc, number);
    }
    Some(rational_literal(&BigRational::from_integer(acc)))
}

/// `lcm(a, b, …)` with two or more integer arguments: the least common multiple of all of
/// them, never negative. `None` for any other shape, so the call stays as typed.
fn eval_lcm(children: &[Expr], settings: &EvalSettings) -> Option<Expr> {
    let numbers = integers(children, settings)?;
    if numbers.len() < 2 {
        return None;
    }
    let mut acc = numbers[0].clone();
    for number in &numbers[1..] {
        acc = lcm(&acc, number);
    }
    Some(rational_literal(&BigRational::from_integer(acc)))
}

// ---------------------------------------------------------------- comb

/// `comb(n, k)` with `n` an exact rational and `k` an integer: the generalised binomial
/// coefficient `n(n-1)…(n-k+1)/k!` for `k ≥ 0`, `0` for `k < 0`, and for a non-negative
/// integer `n` with `k > n` also `0`, without computing anything and whatever the size of
/// `k`; a `k` beyond [`MAX_COMB_K`] gives `None`, so the call stays unevaluated. `None` for
/// any other shape as well.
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
        return Some(rational_literal(&zero()));
    }
    // A non-negative integer n: the coefficient is symmetric in k and n - k, so the loop runs
    // over the smaller of the two.
    let n_nonneg_integer = n.is_integer() && n.numer().sign() != Sign::Minus;
    if n_nonneg_integer && k_int > n.numer() {
        return Some(rational_literal(&zero()));
    }
    let k = u64::try_from(k_int).ok()?;
    if k > MAX_COMB_K {
        return None;
    }
    let steps = if n_nonneg_integer {
        u64::try_from(k_int.clone().min(n.numer() - k_int)).ok()?
    } else {
        k
    };
    Some(rational_literal(&binomial(n, steps)))
}

/// The generalised binomial coefficient `comb(n, k)` for a non-negative `k`, as an exact
/// rational, built term by term so every intermediate value is the exact `comb(n, i)`.
fn binomial(n: &BigRational, k: u64) -> BigRational {
    let mut acc = BigRational::from_integer(BigInt::from(1));
    for i in 1..=k {
        let term = n - BigRational::from_integer(BigInt::from(i - 1));
        acc = acc * term / BigRational::from_integer(BigInt::from(i));
    }
    acc
}

// ---------------------------------------------------------------- helpers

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
        .map(|value| {
            if value.is_integer() {
                Some(value.numer().clone())
            } else {
                None
            }
        })
        .collect()
}

/// The floor modulo `a mod b`: the remainder carrying the sign of `b`; `a` itself when `b` is
/// zero.
fn floor_mod(a: &BigInt, b: &BigInt) -> BigInt {
    if b.sign() == Sign::NoSign {
        return a.clone();
    }
    let r = a % b;
    if r.sign() != Sign::NoSign && (r.sign() == Sign::Minus) != (b.sign() == Sign::Minus) {
        r + b
    } else {
        r
    }
}

/// The greatest common divisor of `a` and `b`, never negative (Euclid's algorithm on the
/// magnitudes).
fn gcd(a: &BigInt, b: &BigInt) -> BigInt {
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
fn lcm(a: &BigInt, b: &BigInt) -> BigInt {
    if a.sign() == Sign::NoSign || b.sign() == Sign::NoSign {
        BigInt::from(0)
    } else {
        abs(&(a * b)) / gcd(a, b)
    }
}

/// The absolute value of `n`.
fn abs(n: &BigInt) -> BigInt {
    if n.sign() == Sign::Minus {
        -n
    } else {
        n.clone()
    }
}

/// The exact rational 0.
fn zero() -> BigRational {
    BigRational::from_integer(BigInt::from(0))
}
