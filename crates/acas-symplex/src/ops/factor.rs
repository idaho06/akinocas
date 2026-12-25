//! Factor with the amounts Trivial, Squarefree, Rational, raDical and Complex. raDical
//! and Complex split each irreducible rational factor over the field of its roots'
//! radicals (see [`extension`]).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use acas_engine::{
    Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, FactorAmount, OpKind,
    SimplifyOptions,
};
use acas_expr::build::{add, div, int, mul, neg, pow};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Head, Name};
use num_bigint::BigInt;
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::prelude::Complex64;

use crate::context::{
    declare_except, declared_context, free_names, from_ex, has_free_variable, new_context,
    single_var, target_vars, to_ex,
};
use crate::present::{
    contains_sym, flatten_groups, is_number_literal, is_zero, present, product, symbol_factor,
};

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

/// Factors `expr` as far as `amount`, with respect to `vars` (empty means
/// all free variables). A relation is factored side by side, keeping the head the user typed. A
/// node holding a `piecewise` with an undefined condition never reaches symplex, which would
/// decide that condition and drop its case: the shared guard maps past it (see
/// [`super::piecewise::map_held`]), and the rebuilt groups are flattened.
pub(crate) fn factor(
    expr: &Expr,
    amount: FactorAmount,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    super::per_side(expr, |e| factor_guarded(e, amount, vars, settings))
}

/// [`one`] behind the shared guard: a part with nothing held factors whole; a held node is
/// mapped past, and the rebuilt groups are flattened (the guard rebuilds them nested, and
/// [`present`] would reorder terms the map placed in place — see
/// [`crate::present::flatten_groups`]; an echo of [`one`] is not presented either).
fn factor_guarded(
    expr: &Expr,
    amount: FactorAmount,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    if !super::piecewise::holds_undefined(expr, settings) {
        return one(expr, amount, vars, settings);
    }
    super::piecewise::map_held(expr, settings, &|e| one(e, amount, vars, settings))
        .map(flatten_groups)
}

/// A Factor request's output: [`factor`]'s one result, no note, no warning.
pub(crate) fn run(
    expr: &Expr,
    amount: FactorAmount,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![factor(expr, amount, vars, settings)?],
        note: None,
        warning: None,
    })
}

/// Factors one non-relation expression. An integer ≥ 2, or a constant expression that evaluates to
/// one (see [`constant_integer`]), goes to [`factor_integer`]; anything
/// else runs in a fresh symplex context (see [`declared_context`]) as in Simplify: the free
/// variables are declared and the expression is converted (see
/// [`to_ex`]). raDical and Complex declare the one variable complex instead (see
/// [`declare_except`]), so that solving the factors finds their complex roots too.
fn one(
    expr: &Expr,
    amount: FactorAmount,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    if let Some(n) = constant_integer(expr, vars, settings) {
        return Ok(factor_integer(&n));
    }
    let var_set = target_vars(expr, vars);
    let var = single_var(&var_set);
    let ctx = match (amount, var) {
        (FactorAmount::Radical | FactorAmount::Complex, Some(v)) => {
            let ctx = new_context();
            declare_except(&ctx, expr, settings, &[v])?;
            ctx
        }
        _ => declared_context(expr, settings)?,
    };
    let ex = to_ex(&ctx, expr)?;
    match amount {
        FactorAmount::Trivial => trivial(&ex, expr),
        FactorAmount::Squarefree => squarefree(&ctx, &ex, &var_set, expr),
        FactorAmount::Rational => rational(&ctx, &ex, &var_set, expr),
        FactorAmount::Radical | FactorAmount::Complex => {
            extension::run(&ctx, &ex, &var_set, amount, expr)
        }
    }
}

/// Converts a symplex value back to our presented AST.
fn to_expr(ex: &Ex) -> Result<Expr, EngineError> {
    Ok(present(from_ex(ex)?))
}

/// An integer ≥ 2 factors into primes, ascending; a prime stays itself.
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

/// The integer ≥ 2 that `expr` is or evaluates to, when it has no free variable and the caller
/// names none: `2^11 - 1` is 2047 and factors like the literal. A constant that does not simplify
/// to such an integer (a fraction, `sin(1)`, a failed simplification) is not one.
fn constant_integer(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> Option<BigInt> {
    let candidate = match expr {
        Expr::Int(n) => n.clone(),
        Expr::Node(..) if vars.is_empty() && !has_free_variable(expr) => {
            let (simplified, _) =
                super::simplify::simplify(expr, &SimplifyOptions::default(), settings).ok()?;
            match simplified {
                Expr::Int(n) => n,
                _ => return None,
            }
        }
        _ => return None,
    };
    (candidate >= BigInt::from(2)).then_some(candidate)
}

/// Trivial: the common factor of the terms (`factor_terms`), pulled out in our AST; the input
/// unchanged when the common factor is one.
fn trivial(ex: &Ex, input: &Expr) -> Result<Expr, EngineError> {
    let (gcd, inner) = ex.factor_terms();
    let gcd_e = to_expr(&gcd)?;
    if is_one_or_neg_one(&gcd_e) {
        return Ok(input.clone());
    }
    Ok(present(mul(vec![gcd_e, to_expr(&inner)?])))
}

/// Squarefree: `sqf_list(var)` rebuilt as the content times the powers of the squarefree
/// factors, in our AST (see [`join`]). The variable is the chosen one, or the only free
/// variable; with several variables it is refused.
fn squarefree(
    ctx: &Context,
    ex: &Ex,
    vars: &BTreeSet<&str>,
    input: &Expr,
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
    let content = content_of(&content)?;
    if content.is_none() && parts.iter().all(|(_, m)| *m == 1) {
        return Ok(input.clone());
    }
    let mut factors = Vec::new();
    for (part, mult) in &parts {
        factors.push(power(to_expr(part)?, *mult));
    }
    Ok(join(content, factors, Some(var), ctx))
}

/// Rational: the content and the irreducible factors over the rationals — `factor(var)` with
/// one variable, `factor_all()` with several. A quotient (a non-constant denominator) is
/// simplified first — by the rational pass of Simplify (see [`super::rational::pass`]), which
/// cancels common factors over all variables — then put in lowest terms with `ratsimp`: the
/// pass leaves a sum of fractions with different denominators alone, and `as_numer_denom` of
/// such a sum carries a common integer factor (`1/(2*(2*x + 1)) + 3/2` reads `4*(3*x + 2)`
/// over `4*(2*x + 1)`), so `ratsimp` combines the sum into the one quotient this operation
/// answers and cancels over all variables, integer-primitive. Numerator and denominator of
/// that pair are factored separately and rebuilt as a quotient.
fn rational(
    ctx: &Context,
    ex: &Ex,
    vars: &BTreeSet<&str>,
    input: &Expr,
) -> Result<Expr, EngineError> {
    let var = single_var(vars);
    let (_, denom) = ex.as_numer_denom();
    let quotient = !is_constant_ex(&denom)? || typed_quotient(input);
    let target = if quotient {
        super::rational::pass(ctx, &ex.simplify()).ratsimp()
    } else {
        ex.clone()
    };
    let (numer, denom) = target.as_numer_denom();
    if quotient && !is_constant_ex(&denom)? {
        let (nc, nf, _) = rational_parts(ctx, &numer, var)?;
        let (dc, df, _) = rational_parts(ctx, &denom, var)?;
        return Ok(present(div(join(nc, nf, var, ctx), join(dc, df, var, ctx))));
    }
    let (content, factors, changed) = rational_parts(ctx, &target, var)?;
    if !quotient && content.is_none() && !changed {
        // Nothing to factor: an echo.
        return Ok(input.clone());
    }
    Ok(join(content, factors, var, ctx))
}

/// Whether the typed input `expr` is a top-level quotient with a non-constant denominator.
/// The conversion to symplex cancels an identical numerator/denominator factor at once —
/// `c*(a*g - b*d)/(a*g - b*d)` is already `c` there — so the input's own shape decides too.
fn typed_quotient(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Node(Head::Div, args) if matches!(args.as_slice(), [_, denom] if !is_constant(denom))
    )
}

/// The content (unless one or −1) and the irreducible factors of `ex` over the rationals, and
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
    let changed = factored != inner;
    let factors = flatten_top(to_expr(&factored)?);
    let content = content_of(&gcd)?;
    Ok((content, factors, changed))
}

/// The content of `ex` as a presented expression, unless it is one or −1 (both are units, so
/// there is no content to pull out): `None` then.
fn content_of(ex: &Ex) -> Result<Option<Expr>, EngineError> {
    let e = to_expr(ex)?;
    Ok(if is_one_or_neg_one(&e) { None } else { Some(e) })
}

/// The content (when not a unit) and the factors as one product in the canonical order (see
/// [`assemble`]).
fn join(content: Option<Expr>, factors: Vec<Expr>, var: Option<&str>, ctx: &Context) -> Expr {
    let mut all = Vec::new();
    if let Some(c) = content {
        all.push(c);
    }
    all.extend(factors);
    assemble(all, var, ctx)
}

/// The factors as one product in the canonical order (see [`order_factors`]), presented. The product
/// is built in our AST, never from symplex values: symplex distributes a number times a sum,
/// so `2*(2*x + 3*y)` would collapse back to `4*x + 6*y`.
fn assemble(factors: Vec<Expr>, var: Option<&str>, ctx: &Context) -> Expr {
    let mut factors = factors;
    order_factors(&mut factors, var, ctx);
    present(product(factors))
}

/// The factor order: the number (the content) first; then the powers of the bare
/// variable (`x`, `x^2` — so `x^3 + x^2` is `x^2*(x + 1)`);
/// then the linear factors — those of base degree 1 with no power (`k == 1`), `(x + c)` — by
/// their constant `c`, the real constants first, descending, then the non-real ones by real
/// part descending and imaginary part descending (the constants are compared numerically, see
/// [`numeric_key`]); then every other polynomial factor, by total degree `k·d` ascending, then
/// base degree `d` ascending, then the base's next-to-leading coefficient `coeffs[d-1]`
/// numerically, descending. The key of a power `base^k` is computed from the base alone, never
/// by expanding the power, so `(x + 1)^30` costs one `x + 1`, not 2^30 nodes.
/// Factors that are not polynomials in the variable keep symplex's order at the end. With
/// several variables nothing moves here: the presentation pass (see [`present`]) puts the
/// numbers first.
fn order_factors(factors: &mut Vec<Expr>, var: Option<&str>, ctx: &Context) {
    let Some(var) = var else {
        // Several variables: the factors keep symplex's order; the presentation pass puts the
        // numbers first.
        return;
    };
    let mut content: Vec<Expr> = Vec::new();
    let mut var_powers: Vec<(BigInt, Expr)> = Vec::new();
    let mut linear: Vec<(Option<Complex64>, Expr)> = Vec::new();
    let mut higher: Vec<HigherFactor> = Vec::new();
    let mut rest: Vec<Expr> = Vec::new();
    for factor in factors.drain(..) {
        if free_names(&factor).is_empty() {
            // The number (the content): a literal or any constant, `sqrt(2)` included.
            content.push(factor);
        } else if let Some(exp) = bare_var_power(&factor, var) {
            var_powers.push((exp, factor));
        } else if let Some((coeffs, k)) = poly_factor(&factor, var) {
            // The sort key is computed once per factor, not inside every comparison.
            let coeffs = trim_zeros(coeffs);
            let d = coeffs.len().saturating_sub(1);
            if d == 0 {
                // A constant base: not a polynomial factor in the variable.
                rest.push(factor);
            } else if k == BigInt::ONE && d == 1 {
                linear.push((numeric_key(ctx, &coeffs[0]), factor));
            } else {
                higher.push(HigherFactor {
                    total: k * BigInt::from(d),
                    degree: d,
                    key: numeric_key(ctx, &coeffs[d - 1]),
                    factor,
                });
            }
        } else {
            // Not a polynomial in the variable: symplex's order, at the end.
            rest.push(factor);
        }
    }
    var_powers.sort_by(|(a, _), (b, _)| a.cmp(b));
    // A stable sort: factors whose constant does not evaluate keep symplex's order.
    linear.sort_by(|(ka, _), (kb, _)| cmp_keys_desc(ka, kb));
    higher.sort_by(|a, b| {
        a.total
            .cmp(&b.total)
            .then_with(|| a.degree.cmp(&b.degree))
            .then_with(|| cmp_keys_desc(&a.key, &b.key))
    });
    factors.extend(content);
    factors.extend(var_powers.into_iter().map(|(_, f)| f));
    factors.extend(linear.into_iter().map(|(_, f)| f));
    factors.extend(higher.into_iter().map(|h| h.factor));
    factors.extend(rest);
}

/// One higher-degree polynomial factor with its sort key (see [`order_factors`]).
struct HigherFactor {
    /// The total degree `k·d`.
    total: BigInt,
    /// The base's degree `d`.
    degree: usize,
    /// The base's next-to-leading coefficient, numerically.
    key: Option<Complex64>,
    /// The factor itself.
    factor: Expr,
}

/// The base's coefficients and the power of one polynomial factor: `Pow(base, Int k)` with
/// `k ≥ 1` gives `(poly_coeffs(base), k)` — the power is split off, never expanded; any
/// other factor gives `(poly_coeffs(factor), 1)`. `None` when the base is not a
/// polynomial in `var`.
fn poly_factor(factor: &Expr, var: &str) -> Option<(Vec<Expr>, BigInt)> {
    let (base, k) = if let Expr::Node(Head::Pow, args) = factor
        && let [base, Expr::Int(k)] = args.as_slice()
        && *k >= BigInt::ONE
    {
        (base, k.clone())
    } else {
        (factor, BigInt::ONE)
    };
    Some((poly_coeffs(base, var)?, k))
}

/// The exponent when `factor` is a power of the bare variable (`x`, `x^m`); `None` otherwise.
fn bare_var_power(factor: &Expr, var: &str) -> Option<BigInt> {
    let (name, exp) = symbol_factor(factor)?;
    (name == var).then_some(exp)
}

/// The numeric value of a constant, for the factor-order keys: the expression converted in
/// `ctx` and evaluated to a complex number; `None` when it has free variables or does not
/// evaluate.
fn numeric_key(ctx: &Context, e: &Expr) -> Option<Complex64> {
    to_ex(ctx, e).ok()?.eval_complex64().ok()
}

/// The descending order of two precomputed factor keys (see [`cmp_constant_desc`]); a
/// constant that does not evaluate compares equal, so the stable sort keeps symplex's order.
fn cmp_keys_desc(a: &Option<Complex64>, b: &Option<Complex64>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => cmp_constant_desc(x, y),
        _ => Ordering::Equal,
    }
}

/// The order of two constants: the real ones first, by descending value; then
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
/// coefficient arithmetic is our plain AST, unsimplified. A `Pow` is expanded only when its
/// base is a monomial (a coefficient vector with exactly one non-zero entry, like `x` or
/// `2*x`) and the exponent is at most 64; any other power is not expanded (`None`), so a key
/// never builds 2^30 nodes.
fn poly_coeffs(e: &Expr, var: &str) -> Option<Vec<Expr>> {
    match e {
        Expr::Node(Head::Neg, args) => match args.as_slice() {
            [inner] => poly_coeffs(inner, var).map(|cs| cs.into_iter().map(neg).collect()),
            _ => None,
        },
        _ if !contains_sym(e, var) => Some(vec![e.clone()]),
        Expr::Sym(name) if name.as_str() == var => Some(vec![int(0), int(1)]),
        Expr::Node(Head::Pow, args) => match args.as_slice() {
            [base, Expr::Int(k)] if *k >= BigInt::ONE => {
                // Powers above 64 are not expanded, and neither is a non-monomial base.
                let m = u32::try_from(k).ok().filter(|&m| m <= 64)?;
                let p = poly_coeffs(base, var)?;
                if p.iter().filter(|c| !is_zero(c)).count() != 1 {
                    return None;
                }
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

/// The product of two coefficient vectors (polynomial multiplication, unsimplified). A unit
/// operand folds into the other: `+1` returns it unchanged, `−1` negates it (see [`neg`]).
fn convolve(a: &[Expr], b: &[Expr]) -> Vec<Expr> {
    let mut out = vec![int(0); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            if is_zero(x) || is_zero(y) {
                continue;
            }
            let m = if is_one(x) {
                y.clone()
            } else if is_neg_one(x) {
                neg(y.clone())
            } else if is_one(y) {
                x.clone()
            } else if is_neg_one(y) {
                neg(x.clone())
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

/// Whether `e` is the number one or its negation — both are units, so neither is a content
/// to pull out (unlike [`present`]'s `is_one`, a `Neg` does not count there).
fn is_one_or_neg_one(e: &Expr) -> bool {
    is_one(e) || is_neg_one(e)
}

/// Whether `e` is the literal one (a `Neg` of [`is_neg_one`] counts too, so `−(−1)` is one).
fn is_one(e: &Expr) -> bool {
    match e {
        Expr::Int(n) => *n == BigInt::ONE,
        Expr::Rational(q) => *q.numer() == BigInt::ONE && *q.denom() == BigInt::ONE,
        Expr::Node(Head::Neg, args) => matches!(args.as_slice(), [inner] if is_neg_one(inner)),
        _ => false,
    }
}

/// Whether `e` is the literal minus one (a `Neg` of [`is_one`] counts too, so `−(−(−1))` is
/// minus one).
fn is_neg_one(e: &Expr) -> bool {
    match e {
        Expr::Int(n) => *n == BigInt::from(-1),
        Expr::Rational(q) => *q.numer() == BigInt::from(-1) && *q.denom() == BigInt::ONE,
        Expr::Node(Head::Neg, args) => matches!(args.as_slice(), [inner] if is_one(inner)),
        _ => false,
    }
}

/// Whether `e` is a constant (a number literal or a reserved constant), so that a denominator
/// of this kind does not make the expression a quotient.
fn is_constant(e: &Expr) -> bool {
    match e {
        Expr::Sym(name) => CONSTANTS.contains(&name.as_str()),
        Expr::Node(Head::Neg, args) => matches!(args.as_slice(), [inner] if is_constant(inner)),
        _ => is_number_literal(e),
    }
}

/// Whether the symplex value `ex` is such a constant (see [`is_constant`]), without the
/// presentation pass: the conversion is raw, and the one presentation rule that could flip
/// the verdict — a negative non-integer rational presents as a quotient, not a constant —
/// is checked here.
fn is_constant_ex(ex: &Ex) -> Result<bool, EngineError> {
    let e = from_ex(ex)?;
    Ok(match &e {
        Expr::Node(Head::Neg, args) if matches!(args.as_slice(), [Expr::Rational(_)]) => false,
        _ => is_constant(&e),
    })
}

/// `base^mult` — `base` itself when `mult == 1`.
fn power(base: Expr, mult: u32) -> Expr {
    if mult == 1 {
        base
    } else {
        pow(base, Expr::Int(BigInt::from(mult)))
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
