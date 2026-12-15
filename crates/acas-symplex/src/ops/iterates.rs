//! Evaluation of `iterate(f, x, x0, n)` and of `iterates(f, x, x0, n)` / `iterates(f, x, x0)`:
//! the `n`-th term of the iteration of `f` starting at `x0`, and the list of its terms. The
//! walk in [`super::lists`] hands the calls here with their arguments already evaluated, and
//! their value replaces the call.
//!
//! Invariants: a count that does not reduce to a non-negative integer leaves the call
//! unchanged; more than [`MAX_ELEMENTS`] steps or terms are refused; every term is the
//! simplification of the body with the variable at the previous term, so the terms stay
//! small; and a binder inside the body that binds the variable is evaluated once before the
//! loop (see [`super::lists::evaluate_inner_binders`]). A count-less `iterates` runs until a
//! term repeats an earlier one, the repeating term included as the last element: the terms
//! compare structurally, or under Approximate as values rounded one digit beyond the
//! request's digits (see [`term_key`]), so the repeat test is decided past what the request
//! displays — two terms that merely print the same at the request's digits are still
//! distinct values.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::{Expr, Name, substitute};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::lists::{
    EvalMode, MAX_ELEMENTS, evaluate_inner_binders, list_node, reduce_number, simplify_one,
};
use super::simplify::numeric_value;

/// `iterate(f, x, x0, n)`: the `n`-th term of `x0, f(x0), f(f(x0)), …` — one expression, not a
/// list; `n = 0` is `x0`. `n` must reduce to a non-negative integer, else the call is left
/// unchanged; past the cap it is refused like `iterates` (see [`step_count`]).
pub(crate) fn eval_iterate(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [body, var, start, count] = children else {
        return Ok(node.clone());
    };
    let Expr::Sym(var) = var else {
        return Ok(node.clone());
    };
    let Some(steps) = step_count(count, "iterate", settings)? else {
        return Ok(node.clone());
    };
    let mut terms = iterate_terms(body, var, start, steps, settings)?;
    terms
        .pop()
        .ok_or_else(|| EngineError::Internal("an iteration has at least its start term".to_owned()))
}

/// `iterates(f, x, x0, n)`: the list of the `n + 1` terms starting at `x0` (see
/// [`iterate_terms`]); `iterates(f, x, x0)` without a count runs until a term repeats an
/// earlier one, the repeating term included as the last element (see [`eval_iterates_open`]).
/// A count that does not reduce to a non-negative integer leaves the call unchanged.
pub(crate) fn eval_iterates(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
    mode: EvalMode,
) -> Result<Expr, EngineError> {
    match children {
        [body, var, start, count] => {
            let Expr::Sym(var) = var else {
                return Ok(node.clone());
            };
            let Some(steps) = step_count(count, "iterates", settings)? else {
                return Ok(node.clone());
            };
            Ok(list_node(iterate_terms(body, var, start, steps, settings)?))
        }
        [body, var, start] => {
            let Expr::Sym(var) = var else {
                return Ok(node.clone());
            };
            eval_iterates_open(body, var, start, settings, mode)
        }
        _ => Ok(node.clone()),
    }
}

/// `iterates(f, x, x0)` without a count: the terms from `x0` until one equals an earlier term,
/// the repeating term included as the last element, so `iterates(5-6/x, x, 2)` is `[2, 2]`.
/// Terms compare as simplified (see [`iterate_terms`]) — structurally, or under Approximate as
/// values rounded one digit beyond the request's digits (see [`term_key`]). No repeat within
/// [`MAX_ELEMENTS`] terms is an error that asks for a count.
fn eval_iterates_open(
    body: &Expr,
    var: &Name,
    start: &Expr,
    settings: &EvalSettings,
    mode: EvalMode,
) -> Result<Expr, EngineError> {
    let body = evaluate_inner_binders(body, var, settings);
    let cap = MAX_ELEMENTS as usize;
    let mut term = simplify_one(start, settings)?;
    let mut terms = vec![term.clone()];
    let mut keys = vec![term_key(&term, mode)];
    while terms.len() < cap {
        term = next_term(&body, var, &term, settings)?;
        let key = term_key(&term, mode);
        let repeated = terms
            .iter()
            .zip(keys.iter())
            .any(|(earlier, earlier_key)| same_term(earlier, earlier_key, &term, &key));
        terms.push(term.clone());
        keys.push(key);
        if repeated {
            return Ok(list_node(terms));
        }
    }
    Err(EngineError::Unsupported(format!(
        "iterates: no term repeats within {MAX_ELEMENTS} terms; give a count, as in iterates(f, x, x0, n)"
    )))
}

/// The step count of an `iterate`/`iterates` call's count argument: `Ok(None)` — the call
/// stays unchanged — when it does not reduce to a non-negative integer; an error past the
/// cap, the same one `iterates` gives for an over-long range.
fn step_count(
    count: &Expr,
    name: &str,
    settings: &EvalSettings,
) -> Result<Option<usize>, EngineError> {
    let Some(n) = reduce_number(count, settings) else {
        return Ok(None);
    };
    if !n.is_integer() || n.numer().sign() == Sign::Minus {
        return Ok(None);
    }
    if n.numer() > &BigInt::from(MAX_ELEMENTS) {
        return Err(EngineError::Unsupported(format!(
            "{name}: more than {MAX_ELEMENTS} steps"
        )));
    }
    let steps = usize::try_from(n.to_integer()).map_err(|_| {
        EngineError::Internal(format!(
            "a step count of at most {MAX_ELEMENTS} does not fit a usize"
        ))
    })?;
    Ok(Some(steps))
}

/// The `steps + 1` terms of the iteration that starts at `start`: the simplified `start`, then
/// each next term the simplification of `body` with `var` at the previous term, so the terms
/// stay small. A binder inside `body` that binds `var` is evaluated once before the loop (see
/// [`super::lists::evaluate_inner_binders`]).
fn iterate_terms(
    body: &Expr,
    var: &Name,
    start: &Expr,
    steps: usize,
    settings: &EvalSettings,
) -> Result<Vec<Expr>, EngineError> {
    let body = evaluate_inner_binders(body, var, settings);
    let mut term = simplify_one(start, settings)?;
    let mut terms = Vec::with_capacity(steps + 1);
    terms.push(term.clone());
    for _ in 0..steps {
        term = next_term(&body, var, &term, settings)?;
        terms.push(term.clone());
    }
    Ok(terms)
}

/// One iteration step: `body` with `var` at `term`, simplified.
fn next_term(
    body: &Expr,
    var: &Name,
    term: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let substituted = substitute(body, &[(Expr::Sym(var.clone()), term.clone())]);
    simplify_one(&substituted, settings)
}

/// Whether two terms of a count-less `iterates` count as the same value: equal rounded keys
/// (see [`term_key`]) when both terms are numbers, else structural equality.
fn same_term(
    earlier: &Expr,
    earlier_key: &Option<BigRational>,
    term: &Expr,
    key: &Option<BigRational>,
) -> bool {
    match (earlier_key, key) {
        (Some(a), Some(b)) => a == b,
        _ => earlier == term,
    }
}

/// The comparison key of one term under `mode`: under Approximate the term's value rounded to
/// one more significant decimal digit than the request's `digits` (see [`rounded_sig`]), so
/// the repeat test is decided past the displayed precision; `None` under Exact and for a
/// non-numeric term, so those compare structurally.
fn term_key(term: &Expr, mode: EvalMode) -> Option<BigRational> {
    match mode {
        EvalMode::Approx(digits) => {
            numeric_value(term).map(|value| rounded_sig(&value, digits + 1))
        }
        _ => None,
    }
}

/// `q` rounded to `digits` significant decimal digits, as an exact rational: the value a
/// `digits`-digit decimal form of `q` stands for. The exponent range is clamped, so a term
/// beyond any printable decimal rounds through the clamp instead of building a huge power.
fn rounded_sig(q: &BigRational, digits: u32) -> BigRational {
    if q.numer().sign() == Sign::NoSign {
        return BigRational::from_integer(BigInt::from(0));
    }
    let negative = q.numer().sign() == Sign::Minus;
    // |q|'s numerator and denominator, both positive; they are coprime, so rebuilding the
    // fraction below does not reduce anything.
    let num = if negative {
        -q.numer().clone()
    } else {
        q.numer().clone()
    };
    let den = q.denom().clone();
    // e = floor(log10(|q|)), exact: |q| lies within a factor of ten of 10^shift, where shift
    // is the difference of the decimal digit counts of numerator and denominator, and one
    // comparison decides the side — |q| >= 10^shift, that is num * 10^(-shift) >= den when
    // shift < 0 and num >= den * 10^shift when shift >= 0.
    let shift = num.magnitude().to_string().len() as i64 - den.magnitude().to_string().len() as i64;
    let e = if &num * pow10((-shift).max(0)) >= &den * pow10(shift.max(0)) {
        shift
    } else {
        shift - 1
    };
    // Round |q| * 10^(digits - 1 - e) to an integer, halves away from zero, then shift back.
    let s = i64::from(digits.max(1)) - 1 - e;
    let (scaled_num, scaled_den) = if s >= 0 {
        (num * pow10(s), den)
    } else {
        (num, den * pow10(-s))
    };
    let mantissa = (BigInt::from(2) * scaled_num + &scaled_den) / (BigInt::from(2) * scaled_den);
    let value = if s >= 0 {
        BigRational::new(mantissa, pow10(s))
    } else {
        BigRational::from_integer(mantissa * pow10(-s))
    };
    if negative { -value } else { value }
}

/// 10^`exp` for a non-negative `exp`, clamped past a million digits.
fn pow10(exp: i64) -> BigInt {
    BigInt::from(10).pow(exp.clamp(0, 1_000_000) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rat(num: i64, den: i64) -> BigRational {
        BigRational::new(BigInt::from(num), BigInt::from(den))
    }

    #[test]
    fn rounded_sig_rounds_to_significant_decimal_digits() {
        // 19383245631651222877832755/6461081871212274789450257 is 3.0000000027881…, whose
        // 10-digit decimal form is 3.000000003.
        let big = BigRational::new(
            BigInt::parse_bytes(b"19383245631651222877832755", 10).unwrap(),
            BigInt::parse_bytes(b"6461081871212274789450257", 10).unwrap(),
        );
        assert_eq!(
            rounded_sig(&big, 10),
            BigRational::new(
                BigInt::parse_bytes(b"3000000003", 10).unwrap(),
                BigInt::from(1_000_000_000),
            )
        );
        assert_eq!(rounded_sig(&rat(1, 3), 3), rat(333, 1000));
        assert_eq!(rounded_sig(&rat(2, 3), 3), rat(667, 1000));
        assert_eq!(rounded_sig(&rat(-1234, 1), 2), rat(-1200, 1));
        assert_eq!(rounded_sig(&rat(1, 1000), 2), rat(1, 1000));
        assert_eq!(rounded_sig(&rat(0, 1), 7), rat(0, 1));
    }
}
