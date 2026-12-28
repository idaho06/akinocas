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
//! compare structurally, or under an approximate mode ([`EvalMode::Approx`],
//! [`EvalMode::DeferFactorApprox`]) as values rounded one digit beyond the given digits (see
//! [`term_key`]), so the repeat test is decided past what the request displays — two terms
//! that merely print the same at the request's digits are still distinct values.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::{Expr, Name, substitute};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::lists::{
    EvalMode, MAX_ELEMENTS, capped_count, evaluate_inner_binders, list_node, push_capped,
    reduce_number, simplify_one,
};
use super::simplify::numeric_value;

/// `iterate(f, x, x0, n)`: the `n`-th term of `x0, f(x0), f(f(x0)), …` — one expression, not a
/// list; `n = 0` is `x0`. `None` — the call stays unchanged — when the arguments do not have
/// its shape or `n` does not reduce to a non-negative integer; past the cap it is refused like
/// `iterates` (see [`step_count`]). The terms' simplification warnings go to `warnings`, at
/// most [`MAX_ADDED_WARNINGS`](super::lists::MAX_ADDED_WARNINGS) distinct ones.
pub(crate) fn eval_iterate(
    children: &[Expr],
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Option<Expr>, EngineError> {
    let Some((body, var, start, Some(count))) = iter_args(children) else {
        return Ok(None);
    };
    let Some(steps) = step_count(count, "iterate", settings)? else {
        return Ok(None);
    };
    let mut collected = Vec::new();
    let Some(body) = evaluate_inner_binders(body, var, settings, &mut collected) else {
        return Ok(None);
    };
    let mut term = simplify_one(start, settings, Some(&mut collected))?;
    for _ in 0..steps {
        term = next_term(&body, var, &term, settings, &mut collected)?;
    }
    push_capped(warnings, collected);
    Ok(Some(term))
}

/// `iterates(f, x, x0, n)`: the list of the `n + 1` terms starting at `x0` (see
/// [`iterate_terms`]); `iterates(f, x, x0)` without a count runs until a term repeats an
/// earlier one, the repeating term included as the last element (see [`eval_iterates_open`]).
/// `None` — the call stays unchanged — when the arguments do not have its shape or the count
/// does not reduce to a non-negative integer. The terms' simplification warnings go to
/// `warnings`, at most [`MAX_ADDED_WARNINGS`](super::lists::MAX_ADDED_WARNINGS) distinct ones.
pub(crate) fn eval_iterates(
    children: &[Expr],
    settings: &EvalSettings,
    mode: EvalMode,
    warnings: &mut Vec<String>,
) -> Result<Option<Expr>, EngineError> {
    let Some((body, var, start, count)) = iter_args(children) else {
        return Ok(None);
    };
    let mut collected = Vec::new();
    let value = match count {
        Some(count) => {
            let Some(steps) = step_count(count, "iterates", settings)? else {
                return Ok(None);
            };
            iterate_terms(body, var, start, steps, settings, &mut collected)?.map(list_node)
        }
        None => eval_iterates_open(body, var, start, settings, mode, &mut collected)?,
    };
    // A call that stays unchanged discards the warnings its evaluation collected.
    if value.is_some() {
        push_capped(warnings, collected);
    }
    Ok(value)
}

/// The `(body, var, start, count)` arguments of an `iterate`/`iterates` call: `count` is `None`
/// for the count-less `iterates(f, x, x0)`. `None` when the arity is another one or `var` is
/// not a symbol, in which case the call is left unchanged.
fn iter_args(children: &[Expr]) -> Option<(&Expr, &Name, &Expr, Option<&Expr>)> {
    let [body, var, rest @ ..] = children else {
        return None;
    };
    let Expr::Sym(var) = var else {
        return None;
    };
    let (start, count) = match rest {
        [start] => (start, None),
        [start, count] => (start, Some(count)),
        _ => return None,
    };
    Some((body, var, start, count))
}

/// `iterates(f, x, x0)` without a count: the terms from `x0` until one equals an earlier term,
/// the repeating term included as the last element, so `iterates(5-6/x, x, 2)` is `[2, 2]`.
/// Terms compare as simplified (see [`iterate_terms`]) — structurally, or under an approximate
/// mode as values rounded one digit beyond the mode's digits (see [`term_key`]). No repeat
/// within [`MAX_ELEMENTS`] terms is an error that asks for a count.
fn eval_iterates_open(
    body: &Expr,
    var: &Name,
    start: &Expr,
    settings: &EvalSettings,
    mode: EvalMode,
    warnings: &mut Vec<String>,
) -> Result<Option<Expr>, EngineError> {
    let Some(body) = evaluate_inner_binders(body, var, settings, warnings) else {
        return Ok(None);
    };
    let cap = MAX_ELEMENTS as usize;
    let mut terms = Vec::with_capacity(cap);
    terms.push(simplify_one(start, settings, Some(&mut *warnings))?);
    let mut keys = vec![term_key(&terms[0], mode)];
    while terms.len() < cap {
        // The current term is the last one built; the next one joins `terms` by move.
        let next = next_term(&body, var, &terms[terms.len() - 1], settings, warnings)?;
        let key = term_key(&next, mode);
        let repeated = terms
            .iter()
            .zip(keys.iter())
            .any(|(earlier, earlier_key)| same_term(earlier, earlier_key, &next, &key));
        terms.push(next);
        keys.push(key);
        if repeated {
            return Ok(Some(list_node(terms)));
        }
    }
    Err(EngineError::Unsupported(format!(
        "iterates: no term repeats within {MAX_ELEMENTS} terms; give a count, as in iterates(f, x, x0, n)"
    )))
}

/// The step count of an `iterate`/`iterates` call's count argument: `Ok(None)` — the call
/// stays unchanged — when it does not reduce to a non-negative integer; an error past the
/// cap, the same one `vector` gives for an over-long range (see [`super::lists::capped_count`]).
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
    Ok(Some(capped_count(n.numer(), name, "step")?))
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
    warnings: &mut Vec<String>,
) -> Result<Option<Vec<Expr>>, EngineError> {
    let Some(body) = evaluate_inner_binders(body, var, settings, warnings) else {
        return Ok(None);
    };
    let mut terms = Vec::with_capacity(steps + 1);
    terms.push(simplify_one(start, settings, Some(&mut *warnings))?);
    for _ in 0..steps {
        let next = next_term(&body, var, &terms[terms.len() - 1], settings, warnings)?;
        terms.push(next);
    }
    Ok(Some(terms))
}

/// One iteration step: `body` with `var` at `term`, simplified; the simplification's warnings
/// go to `warnings`.
fn next_term(
    body: &Expr,
    var: &Name,
    term: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    let substituted = substitute(body, &[(Expr::Sym(var.clone()), term.clone())]);
    simplify_one(&substituted, settings, Some(warnings))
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
        // Both keys are reduced fractions, so equality is componentwise; `Ratio`'s own
        // comparison cross-multiplies the numerator and denominator before deciding.
        (Some(a), Some(b)) => a.numer() == b.numer() && a.denom() == b.denom(),
        _ => earlier == term,
    }
}

/// The comparison key of one term under `mode`: under an approximate mode the term's value
/// rounded to one more significant decimal digit than the mode's `digits` (see
/// [`rounded_sig`]), a reduced fraction, so the repeat test is decided past the displayed
/// precision; `None` under the exact modes and for a non-numeric term, so those compare
/// structurally.
fn term_key(term: &Expr, mode: EvalMode) -> Option<BigRational> {
    let digits = mode.approx_digits()?;
    numeric_value(term).map(|value| rounded_sig(&value, digits + 1))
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
