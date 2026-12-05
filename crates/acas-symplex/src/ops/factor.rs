//! Factor with the amounts Trivial, Squarefree, Rational, raDical and Complex
//! (implementation-plan P4.12, P4.13; ADR 0019, ADR 0024 §2; S6 §4; derive-reference §7,
//! §2b checks 7 and 10). raDical and Complex split each irreducible rational factor over the
//! field of its roots' radicals (see [`extension`]).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use acas_engine::{
    Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, FactorAmount, OpKind,
};
use acas_expr::build::{add, div, int, mul, neg, pow};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Head, Name};
use num_bigint::BigInt;
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::prelude::Complex64;

use crate::context::{declare, declare_except, free_names, new_context, to_ex};
use crate::{from_tree, present};

mod extension;

/// What this operation adds to the engine's capabilities: the operation itself and the five
/// amounts implemented here.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![
        Capability::Op(OpKind::Factor),
        Capability::Factor(FactorAmount::Trivial),
        Capability::Factor(FactorAmount::Squarefree),
        Capability::Factor(FactorAmount::Rational),
        Capability::Factor(FactorAmount::Radical),
        Capability::Factor(FactorAmount::Complex),
    ]
}

/// Factors `expr` as far as `amount`, with respect to `vars` (empty means all free variables,
/// as in Derive). A relation is factored side by side and keeps the head the user typed
/// (S6 §1).
pub(crate) fn run(
    expr: &Expr,
    amount: FactorAmount,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    let result = super::per_side(expr, |e| one(e, amount, vars, settings))?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
    })
}

/// Factors one non-relation expression. An integer ≥ 2 goes to [`factor_integer`]; anything
/// else runs in a fresh symplex context (see [`new_context`]) as in Simplify: the free
/// variables are declared and the expression is converted with trig arguments in radians
/// (see [`to_ex`]). raDical and Complex declare the one variable complex, so that solving
/// the factors finds their complex roots too (derive-reference §2b check 4).
fn one(
    expr: &Expr,
    amount: FactorAmount,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    if let Expr::Int(n) = expr
        && *n >= BigInt::from(2)
    {
        return Ok(factor_integer(n));
    }
    let ctx = new_context(settings);
    let var_set = factor_vars(expr, vars);
    let var = single_var(&var_set);
    match (amount, var) {
        (FactorAmount::Radical | FactorAmount::Complex, Some(v)) => {
            declare_except(&ctx, expr, settings, &[v])?;
        }
        _ => declare(&ctx, expr, settings)?,
    }
    let ex = to_ex(&ctx, expr, settings)?;
    match amount {
        FactorAmount::Trivial => trivial(&ex, expr),
        FactorAmount::Squarefree => squarefree(&ctx, &ex, &var_set, expr, settings),
        FactorAmount::Rational => rational(&ctx, &ex, &var_set, expr, settings),
        FactorAmount::Radical | FactorAmount::Complex => {
            extension::run(&ctx, &ex, &var_set, amount, expr, settings)
        }
    }
}

/// The variables to factor in: the request's `vars` when it names them, else the expression's
/// free names (empty `vars` means all, see [`free_names`]).
fn factor_vars<'a>(expr: &'a Expr, vars: &'a [Name]) -> BTreeSet<&'a str> {
    if vars.is_empty() {
        free_names(expr)
    } else {
        vars.iter().map(|v| v.as_str()).collect()
    }
}

/// The one variable of `vars`, when there is exactly one.
fn single_var<'a>(vars: &BTreeSet<&'a str>) -> Option<&'a str> {
    if vars.len() == 1 {
        vars.iter().next().copied()
    } else {
        None
    }
}

/// Converts a symplex value back to our presented AST.
fn to_expr(ex: &Ex) -> Result<Expr, EngineError> {
    Ok(present(from_tree(&ex.to_tree())?))
}

/// An integer ≥ 2 factors into primes, ascending (`360` → `2^3*3^2*5`, derive-reference §7);
/// a prime stays itself.
fn factor_integer(n: &BigInt) -> Expr {
    let primes = symplex::ntheory::factorint(n.clone());
    if primes.len() == 1 && primes[0].1 == 1 {
        return Expr::Int(n.clone());
    }
    let factors: Vec<Expr> = primes
        .iter()
        .map(|(p, m)| power(Expr::Int(p.clone()), *m))
        .collect();
    present(product(factors))
}

/// Trivial: the common factor of the terms (`factor_terms`), pulled out in our AST; the input
/// unchanged when the common factor is one.
fn trivial(ex: &Ex, input: &Expr) -> Result<Expr, EngineError> {
    let (gcd, inner) = ex.factor_terms();
    let gcd_e = to_expr(&gcd)?;
    if is_one(&gcd_e) {
        return Ok(input.clone());
    }
    Ok(present(mul(vec![gcd_e, to_expr(&inner)?])))
}

/// Squarefree: `sqf_list(var)` rebuilt as the content times the powers of the squarefree
/// factors, in our AST. The variable is the chosen one, or the only free variable; with
/// several there is nothing this amount does yet.
fn squarefree(
    ctx: &Context,
    ex: &Ex,
    vars: &BTreeSet<&str>,
    input: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let Some(var) = single_var(vars) else {
        if vars.is_empty() {
            // A constant has no variable to factor in.
            return Ok(input.clone());
        }
        return Err(EngineError::Unsupported(
            "squarefree factoring needs one variable".to_owned(),
        ));
    };
    let Some((content, parts)) = ex.sqf_list(&ctx.symbol(var)) else {
        // Not a polynomial in `var`: nothing to factor.
        return Ok(input.clone());
    };
    let content_e = to_expr(&content)?;
    if is_one(&content_e) && parts.iter().all(|(_, m)| *m == 1) {
        return Ok(input.clone());
    }
    let mut factors = Vec::new();
    if !is_one(&content_e) {
        factors.push(content_e);
    }
    for (part, mult) in &parts {
        factors.push(power(to_expr(part)?, *mult));
    }
    Ok(assemble(factors, Some(var), ctx, settings))
}

/// Rational: the content and the irreducible factors over the rationals — `factor(var)` with
/// one variable, `factor_all()` with several. A quotient (a non-constant denominator) is
/// simplified first, to cancel common factors, and then numerator and denominator are factored
/// separately and rebuilt as a quotient.
fn rational(
    ctx: &Context,
    ex: &Ex,
    vars: &BTreeSet<&str>,
    input: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let var = single_var(vars);
    let (_, denom) = ex.as_numer_denom();
    let quotient = !is_constant(&to_expr(&denom)?);
    let target = if quotient { ex.simplify() } else { ex.clone() };
    let (numer, denom) = target.as_numer_denom();
    if quotient && !is_constant(&to_expr(&denom)?) {
        let (nc, nf, _) = rational_parts(ctx, &numer, var)?;
        let (dc, df, _) = rational_parts(ctx, &denom, var)?;
        return Ok(present(div(
            join(nc, nf, var, ctx, settings),
            join(dc, df, var, ctx, settings),
        )));
    }
    let (content, factors, changed) = rational_parts(ctx, &target, var)?;
    if !quotient && content.is_none() && !changed {
        // Nothing to factor: an echo.
        return Ok(input.clone());
    }
    Ok(join(content, factors, var, ctx, settings))
}

/// The content (unless one) and the irreducible factors of `ex` over the rationals, and
/// whether the factorization changed `ex`'s inner part at all.
fn rational_parts(
    ctx: &Context,
    ex: &Ex,
    var: Option<&str>,
) -> Result<(Option<Expr>, Vec<Expr>, bool), EngineError> {
    let (gcd, inner) = ex.factor_terms();
    let factored = match var {
        Some(v) => inner.factor(&ctx.symbol(v)),
        None => inner.factor_all(),
    };
    let inner_e = to_expr(&inner)?;
    let factored_e = to_expr(&factored)?;
    let changed = factored_e != inner_e;
    let factors = flatten_top(factored_e);
    let gcd_e = to_expr(&gcd)?;
    let content = if is_one(&gcd_e) { None } else { Some(gcd_e) };
    Ok((content, factors, changed))
}

/// The content (when not one) and the factors as one product in Derive's order (see
/// [`assemble`]).
fn join(
    content: Option<Expr>,
    factors: Vec<Expr>,
    var: Option<&str>,
    ctx: &Context,
    settings: &EvalSettings,
) -> Expr {
    let mut all = Vec::new();
    if let Some(c) = content {
        all.push(c);
    }
    all.extend(factors);
    assemble(all, var, ctx, settings)
}

/// The factors as one product in Derive's order (see [`order_factors`]), presented. The product
/// is built in our AST, never from symplex values: symplex distributes a number times a sum,
/// so `2*(2*x + 3*y)` would collapse back to `4*x + 6*y`.
fn assemble(factors: Vec<Expr>, var: Option<&str>, ctx: &Context, settings: &EvalSettings) -> Expr {
    let mut factors = factors;
    order_factors(&mut factors, var, ctx, settings);
    present(product(factors))
}

/// Derive's factor order (derive-reference §2b check 10): the number (the content) first;
/// then the powers of the bare variable (`x`, `x^2` — so `x^3 + x^2` is `x^2*(x + 1)`); then
/// the linear factors `(x + c)` by their constant `c`, the real constants first, descending,
/// then the non-real ones by real part descending and imaginary part descending (the constants
/// are compared numerically, see [`numeric_key`]); then the factors of higher degree, by degree
/// ascending, ties by the next coefficient numerically, descending. Factors that are not
/// polynomials in the variable keep symplex's order at the end. With several variables only
/// the numbers move to the front.
fn order_factors(
    factors: &mut Vec<Expr>,
    var: Option<&str>,
    ctx: &Context,
    settings: &EvalSettings,
) {
    let Some(var) = var else {
        // Several variables: only the number moves to the front.
        let mut numbers = Vec::new();
        let mut rest = Vec::new();
        for factor in factors.drain(..) {
            if is_number(&factor) {
                numbers.push(factor);
            } else {
                rest.push(factor);
            }
        }
        factors.extend(numbers);
        factors.extend(rest);
        return;
    };
    let mut content: Vec<Expr> = Vec::new();
    let mut var_powers: Vec<(BigInt, Expr)> = Vec::new();
    let mut linear: Vec<(Expr, Expr)> = Vec::new();
    let mut higher: Vec<(usize, Expr, Expr)> = Vec::new();
    let mut rest: Vec<Expr> = Vec::new();
    for factor in factors.drain(..) {
        if free_names(&factor).is_empty() {
            // The number (the content): a literal or any constant, `sqrt(2)` included.
            content.push(factor);
        } else if let Some(exp) = bare_var_power(&factor, var) {
            var_powers.push((exp, factor));
        } else if let Some(coeffs) = poly_coeffs(&factor, var) {
            let coeffs = trim_zeros(coeffs);
            if coeffs.is_empty() {
                rest.push(factor);
                continue;
            }
            let degree = coeffs.len() - 1;
            if degree == 1 {
                linear.push((coeffs[0].clone(), factor));
            } else if degree >= 2 {
                higher.push((degree, coeffs[degree - 1].clone(), factor));
            } else {
                rest.push(factor);
            }
        } else {
            // Not a polynomial in the variable: symplex's order, at the end.
            rest.push(factor);
        }
    }
    var_powers.sort_by(|(a, _), (b, _)| a.cmp(b));
    // A stable sort: factors whose constant does not evaluate keep symplex's order.
    linear.sort_by(|(ca, _), (cb, _)| cmp_key_desc(ctx, settings, ca, cb));
    higher.sort_by(|(da, na, _), (db, nb, _)| {
        da.cmp(db).then_with(|| cmp_key_desc(ctx, settings, na, nb))
    });
    factors.extend(content);
    factors.extend(var_powers.into_iter().map(|(_, f)| f));
    factors.extend(linear.into_iter().map(|(_, f)| f));
    factors.extend(higher.into_iter().map(|(_, _, f)| f));
    factors.extend(rest);
}

/// The exponent when `factor` is a power of the bare variable (`x`, `x^m`); `None` otherwise.
fn bare_var_power(factor: &Expr, var: &str) -> Option<BigInt> {
    match factor {
        Expr::Sym(name) if name.as_str() == var => Some(BigInt::from(1)),
        Expr::Node(Head::Pow, args) => match args.as_slice() {
            [Expr::Sym(name), Expr::Int(m)] if name.as_str() == var && *m >= BigInt::from(1) => {
                Some(m.clone())
            }
            _ => None,
        },
        _ => None,
    }
}

/// The numeric value of a constant, for the factor-order keys: the expression converted in
/// `ctx` and evaluated to a complex number; `None` when it has free variables or does not
/// evaluate.
fn numeric_key(ctx: &Context, settings: &EvalSettings, e: &Expr) -> Option<Complex64> {
    to_ex(ctx, e, settings).ok()?.eval_complex64().ok()
}

/// Derive's descending order of two constant factors by their keys (see [`cmp_constant_desc`]);
/// a constant that does not evaluate compares equal, so the stable sort keeps symplex's order.
fn cmp_key_desc(ctx: &Context, settings: &EvalSettings, a: &Expr, b: &Expr) -> Ordering {
    match (numeric_key(ctx, settings, a), numeric_key(ctx, settings, b)) {
        (Some(x), Some(y)) => cmp_constant_desc(&x, &y),
        _ => Ordering::Equal,
    }
}

/// Derive's order of two constants (check 10): the real ones first, by descending value; then
/// the non-real ones by real part descending, then imaginary part descending.
fn cmp_constant_desc(a: &Complex64, b: &Complex64) -> Ordering {
    match (a.im == 0.0, b.im == 0.0) {
        (true, true) => b.re.partial_cmp(&a.re).unwrap_or(Ordering::Equal),
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => {
            b.re.partial_cmp(&a.re)
                .unwrap_or(Ordering::Equal)
                .then(b.im.partial_cmp(&a.im).unwrap_or(Ordering::Equal))
        }
    }
}

/// The coefficients of `e` as a polynomial in `var`, ascending, when it is one; `None`
/// otherwise. The coefficients are free of `var`. Used for the factor-order keys only, so the
/// coefficient arithmetic is our plain AST, unsimplified. Powers above 64 are not expanded.
fn poly_coeffs(e: &Expr, var: &str) -> Option<Vec<Expr>> {
    match e {
        Expr::Node(Head::Neg, args) => match args.as_slice() {
            [inner] => poly_coeffs(inner, var).map(|cs| cs.into_iter().map(neg).collect()),
            _ => None,
        },
        _ if !contains_var(e, var) => Some(vec![e.clone()]),
        Expr::Sym(name) if name.as_str() == var => Some(vec![int(0), int(1)]),
        Expr::Node(Head::Pow, args) => match args.as_slice() {
            [base, Expr::Int(k)] if *k >= BigInt::from(1) => {
                // Powers above 64 are not expanded.
                let m = u32::try_from(k).ok().filter(|&m| m <= 64)?;
                let p = poly_coeffs(base, var)?;
                let mut acc = vec![int(1)];
                for _ in 0..m {
                    acc = convolve(&acc, &p);
                }
                Some(acc)
            }
            _ => None,
        },
        Expr::Node(Head::Add, terms) => {
            let mut acc: Vec<Expr> = Vec::new();
            for term in terms {
                acc = add_coeffs(acc, poly_coeffs(term, var)?);
            }
            Some(acc)
        }
        Expr::Node(Head::Mul, factors) => {
            let mut acc = vec![int(1)];
            for factor in factors {
                acc = convolve(&acc, &poly_coeffs(factor, var)?);
            }
            Some(acc)
        }
        _ => None,
    }
}

/// Drops the trailing zero literal coefficients of a polynomial.
fn trim_zeros(mut coeffs: Vec<Expr>) -> Vec<Expr> {
    while coeffs.last().is_some_and(is_zero) {
        coeffs.pop();
    }
    coeffs
}

/// Adds two coefficient vectors elementwise (our AST, unsimplified).
fn add_coeffs(a: Vec<Expr>, b: Vec<Expr>) -> Vec<Expr> {
    let len = a.len().max(b.len());
    (0..len)
        .map(|i| {
            let x = a.get(i).cloned().unwrap_or_else(|| int(0));
            let y = b.get(i).cloned().unwrap_or_else(|| int(0));
            add_expr(x, y)
        })
        .collect()
}

/// The product of two coefficient vectors (polynomial multiplication, unsimplified).
fn convolve(a: &[Expr], b: &[Expr]) -> Vec<Expr> {
    let mut out = vec![int(0); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            if is_zero(x) || is_zero(y) {
                continue;
            }
            let m = if is_one(x) {
                y.clone()
            } else if is_one(y) {
                x.clone()
            } else {
                mul(vec![x.clone(), y.clone()])
            };
            let k = i + j;
            out[k] = add_expr(std::mem::replace(&mut out[k], int(0)), m);
        }
    }
    out
}

/// `a + b`, skipping a zero literal on either side.
fn add_expr(a: Expr, b: Expr) -> Expr {
    if is_zero(&a) {
        b
    } else if is_zero(&b) {
        a
    } else {
        add(vec![a, b])
    }
}

/// Whether `e` is the literal zero.
fn is_zero(e: &Expr) -> bool {
    matches!(e, Expr::Int(n) if *n == BigInt::ZERO)
}

/// Whether `expr` contains the variable `var`.
fn contains_var(expr: &Expr, var: &str) -> bool {
    match expr {
        Expr::Sym(name) => name.as_str() == var,
        Expr::Node(_, children) => children.iter().any(|c| contains_var(c, var)),
        _ => false,
    }
}

/// Whether `e` is the number one (a `Neg` of one counts).
fn is_one(e: &Expr) -> bool {
    match e {
        Expr::Int(n) => *n == BigInt::from(1),
        Expr::Rational(q) => *q.numer() == BigInt::from(1) && *q.denom() == BigInt::from(1),
        Expr::Node(Head::Neg, args) => matches!(args.as_slice(), [inner] if is_one(inner)),
        _ => false,
    }
}

/// Whether `e` is a number literal (possibly negated) — the factors that come first in a
/// product.
fn is_number(e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Rational(_) | Expr::Decimal(_) => true,
        Expr::Node(Head::Neg, args) => matches!(args.as_slice(), [inner] if is_number(inner)),
        _ => false,
    }
}

/// Whether `e` is a constant (a number literal or a reserved constant), so that a denominator
/// of this kind does not make the expression a quotient.
fn is_constant(e: &Expr) -> bool {
    match e {
        Expr::Sym(name) => CONSTANTS.contains(&name.as_str()),
        Expr::Node(Head::Neg, args) => matches!(args.as_slice(), [inner] if is_constant(inner)),
        _ => is_number(e),
    }
}

/// `base^mult` — `base` itself when `mult == 1`.
fn power(base: Expr, mult: u32) -> Expr {
    if mult == 1 {
        base
    } else {
        pow(base, Expr::Int(BigInt::from(mult)))
    }
}

/// A product of factors in our AST: `Mul[...]` when there are several, the factor itself when
/// there is one, `Int 1` when none.
fn product(factors: Vec<Expr>) -> Expr {
    match factors.as_slice() {
        [] => int(1),
        [only] => only.clone(),
        _ => mul(factors),
    }
}

/// The top-level factors of a converted product: its children when it is a `Mul`, else the
/// expression itself.
fn flatten_top(e: Expr) -> Vec<Expr> {
    match e {
        Expr::Node(Head::Mul, factors) => factors,
        other => vec![other],
    }
}
