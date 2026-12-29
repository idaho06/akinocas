//! The normal form of logarithms of constants. Each positive argument is read as a product of
//! powers of positive bases (primes, and what does not factor), the exponents of the terms of a
//! sum that share a cofactor are added, and each cofactor gets one logarithm, divided by the
//! common denominator of its exponents. `abs` of a real constant of known sign is its value
//! (see [`resolve_absolutes`]), so that its logarithm can be read.
//! The pass never changes a value, and what it cannot read keeps its form. It runs after
//! `simplify()`, which moves coefficients back into the arguments.

use std::collections::BTreeMap;

use acas_engine::EvalSettings;
use acas_expr::build::{add, div, func, neg};
use acas_expr::{Expr, Head, print_canonical};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::num_integer::Integer;

use super::simplify::{numeric_value, rational_literal};
use crate::context::{free_names, from_ex, new_context, to_ex, to_radians};
use crate::present;
use crate::present::{contains_sym, product};

/// The largest divisor tried when an integer is factored; a rest without smaller divisors
/// is one base.
const MAX_DIVISOR: u32 = 1_000_000;

/// The largest size in bits of an integer that is factored: each trial division is linear in it.
const MAX_FACTOR_BITS: u64 = 1024;

/// The largest size in bits of the rational part of an argument that is multiplied out.
const MAX_BITS: u64 = 256;

/// The largest power of an irrational base that is multiplied out.
const MAX_SURD_POWER: i64 = 32;

/// The distance from zero below which the sign of a constant counts as unknown.
const SIGN_MARGIN: f64 = 1e-12;

/// How the pass reads and writes.
#[derive(Clone, Copy)]
struct Reading<'a> {
    /// Each base keeps a logarithm of its own.
    split: bool,
    /// A result is being read once more.
    again: bool,
    /// The angle unit the constants are read in.
    settings: &'a EvalSettings,
}

/// `expr` with its logarithms of constants in normal form. With `split`, each base keeps a
/// logarithm of its own.
pub(crate) fn pass(expr: Expr, split: bool, settings: &EvalSettings) -> Expr {
    if !expr.any(|node| is_call(node, "ln")) || expr.any(|node| matches!(node, Expr::Decimal(_))) {
        return expr;
    }
    let how = Reading {
        split,
        again: false,
        settings,
    };
    rewrite(&expr, how).unwrap_or(expr)
}

/// A value converted from symplex, presented with its logarithms of constants in normal form.
/// The angles of such a value are in radians.
pub(crate) fn present_value(value: Expr) -> Expr {
    present(pass(value, false, &EvalSettings::default()))
}

/// The rewritten `expr`, or `None` when nothing in it changes.
fn rewrite(expr: &Expr, how: Reading) -> Option<Expr> {
    let Expr::Node(head, children) = expr else {
        return None;
    };
    match head {
        Head::Add | Head::Mul | Head::Div | Head::Neg => rewrite_sum(expr, how),
        _ if is_call(expr, "ln") => rewrite_sum(expr, how),
        _ => rewrite_children(children, how).map(|children| Expr::Node(head.clone(), children)),
    }
}

/// The rewritten `children`, or `None` when none changes.
fn rewrite_children(children: &[Expr], how: Reading) -> Option<Vec<Expr>> {
    let new: Vec<Option<Expr>> = children.iter().map(|c| rewrite(c, how)).collect();
    new.iter().any(Option::is_some).then(|| {
        new.into_iter()
            .zip(children)
            .map(|(new, old)| new.unwrap_or_else(|| old.clone()))
            .collect()
    })
}

/// `expr` with every `abs` of a real constant of known sign written as its value; `None` when
/// there is none. The result is not simplified.
pub(crate) fn resolve_absolutes(expr: &Expr, settings: &EvalSettings) -> Option<Expr> {
    if !expr.any(|node| is_call(node, "abs")) || expr.any(|node| matches!(node, Expr::Decimal(_))) {
        return None;
    }
    let resolved = expr.map_bottom_up(|node| {
        if is_call(&node, "abs")
            && let Expr::Node(_, args) = &node
            && let Some(value) = real_value(&args[0], settings)
        {
            if value > SIGN_MARGIN {
                return args[0].clone();
            }
            if value < -SIGN_MARGIN {
                return negated(&args[0]);
            }
        }
        node
    });
    (resolved != *expr).then_some(resolved)
}

/// The sum of `terms`, which may be none or one.
fn sum(mut terms: Vec<Expr>) -> Expr {
    match terms.len() {
        0 => Expr::Int(BigInt::ZERO),
        1 => terms.remove(0),
        _ => add(terms),
    }
}

/// `-expr`, term by term for a sum.
fn negated(expr: &Expr) -> Expr {
    let mut parts = Vec::new();
    summands(expr, &mut parts);
    sum(parts
        .into_iter()
        .map(|part| {
            let mut term = Term::read(part);
            term.coefficient = -term.coefficient;
            term.build()
        })
        .collect())
}

/// The value of a real constant, `None` for anything else.
fn real_value(expr: &Expr, settings: &EvalSettings) -> Option<f64> {
    if !free_names(expr).is_empty() || contains_sym(expr, "i") {
        return None;
    }
    let expr = to_radians(expr, settings);
    let value = to_ex(&new_context(), &expr).ok()?.eval_decimal(30).ok()?;
    value.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn is_call(expr: &Expr, function: &str) -> bool {
    matches!(expr, Expr::Node(Head::Fn(name), args)
        if name.as_str() == function && args.len() == 1)
}

/// The powers of bases whose product is a positive constant: exponent by base, keyed by the
/// base's order (integers by value, after every other base) so that equal bases meet.
type Powers = BTreeMap<(Option<BigInt>, String), (Expr, BigRational)>;

/// Multiplies `base^exponent` into `powers`.
fn raise(powers: &mut Powers, base: Expr, exponent: &BigRational) {
    let key = match &base {
        Expr::Int(n) => (Some(n.clone()), String::new()),
        other => (None, print_canonical(other)),
    };
    let entry = powers
        .entry(key)
        .or_insert_with(|| (base, BigRational::from_integer(BigInt::ZERO)));
    entry.1 += exponent;
}

/// Multiplies `arg^exponent` into `powers`; `None` when `arg` is not a constant known to be
/// positive.
fn split_argument(
    arg: &Expr,
    exponent: &BigRational,
    powers: &mut Powers,
    settings: &EvalSettings,
) -> Option<()> {
    if let Some(q) = numeric_value(arg) {
        if q.numer().sign() != Sign::Plus {
            return None;
        }
        factor(q.numer(), exponent, powers);
        factor(q.denom(), &-exponent, powers);
        return Some(());
    }
    if let Expr::Node(head, children) = arg {
        match (head, children.as_slice()) {
            (Head::Mul, factors) => {
                return factors
                    .iter()
                    .try_for_each(|f| split_argument(f, exponent, powers, settings));
            }
            (Head::Div, [numer, denom]) => {
                split_argument(numer, exponent, powers, settings)?;
                return split_argument(denom, &-exponent, powers, settings);
            }
            (Head::Pow, [base, power]) => {
                if let Some(q) = numeric_value(power) {
                    // An even power of a negative base is that power of its opposite.
                    let even = q.is_integer() && q.numer().is_even();
                    let negative =
                        even && real_value(base, settings).is_some_and(|v| v < -SIGN_MARGIN);
                    let opposite;
                    let base = if negative {
                        opposite = negated(base);
                        &opposite
                    } else {
                        base
                    };
                    return split_argument(base, &(exponent * q), powers, settings);
                }
            }
            (Head::Fn(name), [inner]) if name.as_str() == "abs" => {
                let value = real_value(inner, settings)?;
                if value > SIGN_MARGIN {
                    return split_argument(inner, exponent, powers, settings);
                }
                if value < -SIGN_MARGIN {
                    return split_argument(&negated(inner), exponent, powers, settings);
                }
                return None;
            }
            (Head::Fn(name), [radicand]) if name.as_str() == "sqrt" => {
                let half = BigRational::new(1.into(), 2.into());
                return split_argument(radicand, &(exponent * half), powers, settings);
            }
            _ => {}
        }
    }
    if real_value(arg, settings)? <= SIGN_MARGIN {
        return None;
    }
    match content(arg) {
        Some((content, primitive)) => {
            split_argument(&rational_literal(&content), exponent, powers, settings)?;
            raise(powers, primitive, exponent);
        }
        None => raise(powers, arg.clone(), exponent),
    }
    Some(())
}

/// Multiplies the prime factors of the positive `n`, each to `exponent` times its multiplicity,
/// into `powers`.
fn factor(n: &BigInt, exponent: &BigRational, powers: &mut Powers) {
    let one = BigInt::from(1);
    let mut rest = n.clone();
    let mut divisor = BigInt::from(2);
    while rest.bits() <= MAX_FACTOR_BITS
        && divisor <= BigInt::from(MAX_DIVISOR)
        && &divisor * &divisor <= rest
    {
        while rest.is_multiple_of(&divisor) {
            raise(powers, Expr::Int(divisor.clone()), exponent);
            rest /= &divisor;
        }
        divisor += &one;
    }
    if rest > one {
        raise(powers, Expr::Int(rest), exponent);
    }
}

/// The rational content of a sum, when it is not one, and the sum divided by it.
fn content(sum: &Expr) -> Option<(BigRational, Expr)> {
    let Expr::Node(Head::Add, terms) = sum else {
        return None;
    };
    let terms: Vec<Term> = terms.iter().map(Term::read).collect();
    let mut numer = BigInt::ZERO;
    let mut denom = BigInt::from(1);
    for term in &terms {
        numer = numer.gcd(term.coefficient.numer());
        denom = denom.lcm(term.coefficient.denom());
    }
    let content = BigRational::new(numer, denom);
    if content.numer().sign() != Sign::Plus || content == BigRational::from_integer(1.into()) {
        return None;
    }
    let primitive = terms
        .into_iter()
        .map(|mut term| {
            term.coefficient /= &content;
            term.build()
        })
        .collect();
    Some((content, add(primitive)))
}

/// A product read as `coefficient * numerator factors / denominator factors`.
#[derive(Clone)]
struct Term {
    coefficient: BigRational,
    numerator: Vec<Expr>,
    denominator: Vec<Expr>,
}

impl Term {
    fn read(expr: &Expr) -> Term {
        let mut term = Term {
            coefficient: BigRational::from_integer(1.into()),
            numerator: Vec::new(),
            denominator: Vec::new(),
        };
        term.multiply(expr, false);
        term
    }

    fn multiply(&mut self, expr: &Expr, inverted: bool) {
        if let Some(q) = numeric_value(expr)
            && q.numer().sign() != Sign::NoSign
        {
            if inverted {
                self.coefficient /= q;
            } else {
                self.coefficient *= q;
            }
            return;
        }
        match expr {
            Expr::Node(Head::Neg, inner) if inner.len() == 1 => {
                self.coefficient = -self.coefficient.clone();
                self.multiply(&inner[0], inverted);
            }
            Expr::Node(Head::Mul, factors) => {
                for factor in factors {
                    self.multiply(factor, inverted);
                }
            }
            Expr::Node(Head::Div, sides) if sides.len() == 2 => {
                self.multiply(&sides[0], inverted);
                self.multiply(&sides[1], !inverted);
            }
            other if inverted => self.denominator.push(other.clone()),
            other => self.numerator.push(other.clone()),
        }
    }

    fn build(self) -> Expr {
        let negative = self.coefficient.numer().sign() == Sign::Minus;
        let magnitude = if negative {
            -self.coefficient
        } else {
            self.coefficient
        };
        let one = magnitude == BigRational::from_integer(1.into());
        let mut factors = self.numerator;
        if !one || factors.is_empty() {
            factors.insert(0, rational_literal(&magnitude));
        }
        let mut term = product(factors);
        if !self.denominator.is_empty() {
            term = div(term, product(self.denominator));
        }
        if negative { neg(term) } else { term }
    }

    /// Rewrites every factor; whether one changed.
    fn rewrite_factors(&mut self, how: Reading) -> bool {
        let mut changed = false;
        for factor in self.numerator.iter_mut().chain(&mut self.denominator) {
            let new = match &*factor {
                // A logarithm's argument only: the logarithm itself is collected by the sum.
                log @ Expr::Node(head, args) if is_call(log, "ln") => {
                    rewrite_children(args, how).map(|args| Expr::Node(head.clone(), args))
                }
                other => rewrite(other, how),
            };
            if let Some(new) = new {
                *factor = new;
                changed = true;
            }
        }
        changed
    }

    /// Takes the term's logarithm out of it and returns the powers of its argument, when the
    /// term has exactly one logarithm in the numerator, on a positive constant, and none below.
    /// The irrational constant exponent of an argument joins the cofactor, so `ln(3^sqrt(2))`
    /// reads as `sqrt(2) * ln(3)`.
    fn take_logarithm(&mut self, settings: &EvalSettings) -> Option<Powers> {
        let has_log = |f: &Expr| f.any(|node| is_call(node, "ln"));
        let mut logs = self
            .numerator
            .iter()
            .enumerate()
            .filter(|(_, f)| has_log(f));
        let (index, log) = logs.next()?;
        if logs.next().is_some() || self.denominator.iter().any(has_log) || !is_call(log, "ln") {
            return None;
        }
        let Expr::Node(_, args) = log else {
            return None;
        };
        let (argument, exponent) = match &args[0] {
            Expr::Node(Head::Pow, sides)
                if sides.len() == 2
                    && numeric_value(&sides[1]).is_none()
                    && real_value(&sides[1], settings).is_some() =>
            {
                (sides[0].clone(), Some(sides[1].clone()))
            }
            argument => (argument.clone(), None),
        };
        let mut powers = Powers::new();
        let one = BigRational::from_integer(1.into());
        split_argument(&argument, &one, &mut powers, settings)?;
        self.numerator.remove(index);
        if let Some(exponent) = exponent {
            self.multiply(&exponent, false);
        }
        Some(powers)
    }
}

/// The logarithm terms of a sum that share a cofactor.
struct Group {
    /// The cofactor, with coefficient one.
    cofactor: Term,
    /// The sum of the coefficient times the powers of every term.
    powers: Powers,
    /// The terms as they stand, and the position of the first.
    terms: Vec<Expr>,
    position: usize,
}

/// The summands of `expr`, through nested sums.
fn summands<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
    match expr {
        Expr::Node(Head::Add, terms) => terms.iter().for_each(|t| summands(t, out)),
        other => out.push(other),
    }
}

/// [`rewrite`] for a sum, or a single term read as a sum of one.
fn rewrite_sum(expr: &Expr, how: Reading) -> Option<Expr> {
    if !expr.any(|node| is_call(node, "ln")) {
        return None;
    }
    let mut parts = Vec::new();
    summands(expr, &mut parts);
    let mut out: Vec<(usize, Expr)> = Vec::new();
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut changed = false;
    for (position, part) in parts.into_iter().enumerate() {
        let mut term = Term::read(part);
        let rewritten = term.rewrite_factors(how);
        changed |= rewritten;
        let stands = if rewritten {
            term.clone().build()
        } else {
            part.clone()
        };
        let Some(powers) = term.take_logarithm(how.settings) else {
            out.push((position, stands));
            continue;
        };
        let coefficient =
            std::mem::replace(&mut term.coefficient, BigRational::from_integer(1.into()));
        let key = cofactor_key(&term);
        let group = groups.entry(key).or_insert_with(|| Group {
            cofactor: term,
            powers: Powers::new(),
            terms: Vec::new(),
            position,
        });
        for (base, exponent) in powers.into_values() {
            raise(&mut group.powers, base, &(exponent * &coefficient));
        }
        group.terms.push(stands);
    }
    for group in groups.into_values() {
        let position = group.position;
        match write_group(&group, how) {
            Some(new) => {
                changed = true;
                out.extend(new.into_iter().map(|t| (position, t)));
            }
            None => out.extend(group.terms.into_iter().map(|t| (position, t))),
        }
    }
    if !changed {
        return None;
    }
    out.sort_by_key(|(position, _)| *position);
    Some(sum(out.into_iter().map(|(_, term)| term).collect()))
}

fn cofactor_key(term: &Term) -> String {
    let side = |factors: &[Expr]| {
        let mut texts: Vec<String> = factors.iter().map(print_canonical).collect();
        texts.sort();
        texts.join("*")
    };
    format!("{}/{}", side(&term.numerator), side(&term.denominator))
}

/// The largest power one surd base is recognised as of another.
const MAX_ROOT: i32 = 8;

/// The most bases a group compares pairwise.
const MAX_COMPARED: usize = 8;

/// Moves the exponent of a surd base that is a whole power of another onto that one, so that
/// `17 - 12*sqrt(2)` joins `3 - 2*sqrt(2)`, its square root.
fn join_powers(powers: &mut Vec<(Expr, BigRational)>) {
    let surds = powers
        .iter()
        .filter(|(base, _)| !matches!(base, Expr::Int(_)));
    if powers.len() > MAX_COMPARED || surds.count() < 2 {
        return;
    }
    let ctx = new_context();
    let surds: Vec<Option<_>> = powers
        .iter()
        .map(|(base, _)| single_surd(base).then(|| to_ex(&ctx, base).ok()).flatten())
        .collect();
    let mut joined = vec![false; powers.len()];
    for root in 0..powers.len() {
        for other in 0..powers.len() {
            let (Some(a), Some(b)) = (&surds[root], &surds[other]) else {
                continue;
            };
            if root == other || joined[root] || joined[other] {
                continue;
            }
            let power = (-MAX_ROOT..=MAX_ROOT)
                .filter(|&k| k != 0 && k != 1)
                .find(|&k| {
                    let raised = &ctx.int(1) * &a.pow(&ctx.int(i64::from(k)));
                    let difference = &raised.expand().rationalize_denom() - b;
                    difference.expand().is_zero() == Some(true)
                });
            if let Some(k) = power {
                let moved = &powers[other].1 * BigRational::from_integer(k.into());
                powers[root].1 += moved;
                joined[other] = true;
            }
        }
    }
    let mut joined = joined.iter();
    powers.retain(|(_, exponent)| {
        joined.next() == Some(&false) && exponent.numer().sign() != Sign::NoSign
    });
}

/// The terms that replace a group; `None` keeps its own.
fn write_group(group: &Group, how: Reading) -> Option<Vec<Expr>> {
    let mut powers: Vec<(Expr, BigRational)> = group
        .powers
        .values()
        .filter(|(_, exponent)| exponent.numer().sign() != Sign::NoSign)
        .cloned()
        .collect();
    join_powers(&mut powers);
    let common = powers
        .iter()
        .fold(BigInt::from(1), |d, (_, e)| d.lcm(e.denom()));
    let cofactor = &group.cofactor;
    let term = |coefficient: BigRational, log: Option<Expr>| {
        let mut numerator = cofactor.numerator.clone();
        numerator.extend(log);
        Term {
            coefficient,
            numerator,
            denominator: cofactor.denominator.clone(),
        }
        .build()
    };
    let separate = || {
        powers
            .iter()
            .map(|(base, exponent)| match base {
                Expr::Sym(name) if name.as_str() == "e" => term(exponent.clone(), None),
                _ => term(exponent.clone(), Some(func("ln", vec![base.clone()]))),
            })
            .collect::<Vec<_>>()
    };
    let length = |terms: &[Expr]| -> usize {
        terms
            .iter()
            .map(|t| print_canonical(&present(t.clone())).len())
            .sum()
    };
    let single = group.terms.len() == 1;
    // One logarithm with a whole power of its argument has nothing to combine: it changes
    // only for a shorter form.
    let whole_single = single && common == BigInt::from(1) && !how.split;
    let only_e = matches!(&powers[..], [(Expr::Sym(name), _)] if name.as_str() == "e");
    let new = if powers.is_empty() || how.split || only_e {
        separate()
    } else {
        // A single term keeps its sign: `-ln(sqrt(2) + 1)` is not rationalised to
        // `ln(sqrt(2) - 1)`.
        let negative = matches!(
            &group.terms[..],
            [only] if Term::read(only).coefficient.numer().sign() == Sign::Minus
        );
        let merged = merged_argument(&powers, &common, negative).map(|(argument, scale)| {
            if argument == Expr::Int(1.into()) {
                Vec::new()
            } else {
                vec![term(scale.recip(), Some(func("ln", vec![argument])))]
            }
        });
        // One logarithm per cofactor, unless that is longer than one per base.
        let separate = separate();
        match merged {
            Some(merged) if length(&merged) <= length(&separate) => merged,
            // A single logarithm with whole powers is kept rather than taken apart.
            _ if whole_single || length(&separate) >= length(&group.terms) => return None,
            _ => separate,
        }
    };
    if new == group.terms || (whole_single && length(&new) >= length(&group.terms)) {
        None
    } else if let [merged] = &new[..]
        && !how.again
    {
        // A rationalised argument can reduce further, as `sqrt(2)` does to a half of `ln(2)`.
        let again = Reading { again: true, ..how };
        Some(vec![
            rewrite(merged, again).unwrap_or_else(|| merged.clone()),
        ])
    } else {
        Some(new)
    }
}

/// The argument of the one logarithm of `powers` and the factor on the logarithm's inverse:
/// the common denominator of the exponents, negative when the sign goes outside.
fn merged_argument(
    powers: &[(Expr, BigRational)],
    common: &BigInt,
    negative: bool,
) -> Option<(Expr, BigRational)> {
    // `ln(1/2)` stays one logarithm; a fraction outside takes the sign with it.
    let all_negative = powers.iter().all(|(_, e)| e.numer().sign() == Sign::Minus);
    let flip = all_negative && *common != BigInt::from(1);
    let scale = BigRational::from_integer(if flip || negative {
        -common.clone()
    } else {
        common.clone()
    });
    let whole: Vec<(Expr, BigInt)> = powers
        .iter()
        .map(|(base, e)| (base.clone(), (e * &scale).to_integer()))
        .collect();
    Some((multiply_out(&whole)?, scale))
}

/// The product of the powers as one argument; `None` past [`MAX_BITS`] or [`MAX_SURD_POWER`].
fn multiply_out(powers: &[(Expr, BigInt)]) -> Option<Expr> {
    let mut rational = [BigInt::from(1), BigInt::from(1)];
    let mut others: [Vec<Expr>; 2] = [Vec::new(), Vec::new()];
    let mut bits = 0u64;
    for (base, exponent) in powers {
        let below = usize::from(exponent.sign() == Sign::Minus);
        let size = u32::try_from(exponent.magnitude()).ok()?;
        match base {
            Expr::Int(n) => {
                bits = bits.checked_add(n.bits().checked_mul(u64::from(size))?)?;
                if bits > MAX_BITS {
                    return None;
                }
                rational[below] *= n.pow(size);
            }
            other => {
                if i64::from(size) > MAX_SURD_POWER {
                    return None;
                }
                others[below].push(if size == 1 {
                    other.clone()
                } else {
                    acas_expr::build::pow(other.clone(), Expr::Int(size.into()))
                });
            }
        }
    }
    let [mut numer, mut denom] = others;
    for (side, value) in [&mut numer, &mut denom].into_iter().zip(rational) {
        if value != BigInt::from(1) || side.is_empty() {
            side.insert(0, Expr::Int(value));
        }
    }
    let numer = product(numer);
    let quotient = if denom == [Expr::Int(1.into())] {
        numer
    } else {
        div(numer, product(denom))
    };
    Some(rationalize(&quotient).unwrap_or(quotient))
}

/// A quotient that holds the square root of one number only, evaluated with a rational
/// denominator.
fn rationalize(quotient: &Expr) -> Option<Expr> {
    if !single_surd(quotient) {
        return None;
    }
    let (numer, denom) = to_ex(&new_context(), quotient).ok()?.as_numer_denom();
    // The powers of the denominator are multiplied out first: a sum is what rationalises.
    let expanded = &numer.expand() / &denom.expand();
    from_ex(&expanded.rationalize_denom().expand().simplify()).ok()
}

/// Whether `expr` is built from rationals and the square root of one number.
fn single_surd(expr: &Expr) -> bool {
    let mut radicands = Vec::new();
    square_roots_only(expr, &mut radicands) && radicands.len() == 1
}

/// Whether `expr` is built from rationals and square roots by `+ - * /` and whole powers,
/// collecting the distinct radicands.
fn square_roots_only(expr: &Expr, radicands: &mut Vec<BigRational>) -> bool {
    if numeric_value(expr).is_some() {
        return true;
    }
    let Expr::Node(head, children) = expr else {
        return false;
    };
    let mut root = |radicand: &Expr| {
        let value = numeric_value(radicand);
        value.is_some_and(|value| {
            if !radicands.contains(&value) {
                radicands.push(value);
            }
            true
        })
    };
    match (head, children.as_slice()) {
        (Head::Fn(name), [radicand]) if name.as_str() == "sqrt" => root(radicand),
        (Head::Pow, [base, exponent]) => match numeric_value(exponent) {
            Some(e) if e.is_integer() => square_roots_only(base, radicands),
            Some(e) if *e.denom() == BigInt::from(2) => root(base),
            _ => false,
        },
        (Head::Add | Head::Mul | Head::Div | Head::Neg, _) => children
            .iter()
            .all(|child| square_roots_only(child, radicands)),
        _ => false,
    }
}
