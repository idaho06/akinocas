//! Factor with the amounts Trivial, Squarefree and Rational (implementation-plan P4.12;
//! ADR 0019; S6 §4; derive-reference §7). raDical and Complex are a later step (P4.13).

use std::collections::BTreeSet;

use acas_engine::{
    Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, FactorAmount, OpKind,
};
use acas_expr::build::{div, int, mul, pow};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Head, Name};
use num_bigint::BigInt;
use num_rational::BigRational;
use symplex::context::Context;
use symplex::expr::Ex;

use crate::context::{declare, new_context, to_radians};
use crate::{from_tree, present, to_tree};

/// What this operation adds to the engine's capabilities: the operation itself and the three
/// amounts implemented here.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![
        Capability::Op(OpKind::Factor),
        Capability::Factor(FactorAmount::Trivial),
        Capability::Factor(FactorAmount::Squarefree),
        Capability::Factor(FactorAmount::Rational),
    ]
}

/// Factors `expr` as far as `amount`, with respect to `vars` (empty means all free variables,
/// as in Derive). A relation is factored side by side and keeps the head the user typed
/// (S6 §1). Radical and Complex are refused for now (P4.13).
pub(crate) fn run(
    expr: &Expr,
    amount: FactorAmount,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    if matches!(amount, FactorAmount::Radical | FactorAmount::Complex) {
        return Err(EngineError::Unsupported(format!(
            "factor amount {amount:?} is not available yet"
        )));
    }
    let result = super::per_side(expr, |e| one(e, amount, vars, settings))?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
    })
}

/// Factors one non-relation expression. An integer ≥ 2 goes to [`factor_integer`]; anything
/// else runs in a fresh symplex context (see [`new_context`]) as in Simplify: the free
/// variables are declared, trig arguments go to radians, then tree, `from_tree`.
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
    declare(&ctx, expr, settings)?;
    let ex = to_ex(&ctx, expr, settings)?;
    let var_set = factor_vars(expr, vars);
    match amount {
        FactorAmount::Trivial => trivial(&ex, expr),
        FactorAmount::Squarefree => squarefree(&ctx, &ex, &var_set, expr),
        FactorAmount::Rational => rational(&ctx, &ex, &var_set, expr),
        other => Err(EngineError::Unsupported(format!(
            "factor amount {other:?} is not available yet"
        ))),
    }
}

/// The variables to factor in: the request's `vars` when it names them, else the expression's
/// free names (empty `vars` means all).
fn factor_vars(expr: &Expr, vars: &[Name]) -> BTreeSet<String> {
    if vars.is_empty() {
        free_names(expr)
    } else {
        vars.iter().map(|v| v.as_str().to_owned()).collect()
    }
}

/// The distinct names of every `Sym` leaf in `expr`, except the constants — the same free
/// variables the declaration pass in [`crate::context`] declares.
fn free_names(expr: &Expr) -> BTreeSet<String> {
    fn collect<'a>(expr: &'a Expr, names: &mut BTreeSet<&'a str>) {
        match expr {
            Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) => {
                names.insert(name.as_str());
            }
            Expr::Node(_, children) => {
                for child in children {
                    collect(child, names);
                }
            }
            _ => {}
        }
    }
    let mut names = BTreeSet::new();
    collect(expr, &mut names);
    names.into_iter().map(str::to_owned).collect()
}

/// The one variable of `vars`, when there is exactly one.
fn single_var(vars: &BTreeSet<String>) -> Option<&str> {
    match vars.iter().next() {
        Some(only) if vars.len() == 1 => Some(only.as_str()),
        _ => None,
    }
}

/// Converts an expression to a symplex value in `ctx` (the pipeline of Simplify: radians, then
/// tree, then `from_tree`).
fn to_ex(ctx: &Context, expr: &Expr, settings: &EvalSettings) -> Result<Ex, EngineError> {
    let tree = to_tree(&to_radians(expr, settings))?;
    Ok(ctx.from_tree(&tree))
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
    vars: &BTreeSet<String>,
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
    Ok(assemble(factors, Some(var)))
}

/// Rational: the content and the irreducible factors over the rationals — `factor(var)` with
/// one variable, `factor_all()` with several. A quotient (a non-constant denominator) is
/// simplified first, to cancel common factors, and then numerator and denominator are factored
/// separately and rebuilt as a quotient.
fn rational(
    ctx: &Context,
    ex: &Ex,
    vars: &BTreeSet<String>,
    input: &Expr,
) -> Result<Expr, EngineError> {
    let var = single_var(vars).map(str::to_owned);
    let (_, denom) = ex.as_numer_denom();
    let quotient = !is_constant(&to_expr(&denom)?);
    let target = if quotient { ex.simplify() } else { ex.clone() };
    let (numer, denom) = target.as_numer_denom();
    if quotient && !is_constant(&to_expr(&denom)?) {
        let (nc, nf, _) = rational_parts(ctx, &numer, var.as_deref())?;
        let (dc, df, _) = rational_parts(ctx, &denom, var.as_deref())?;
        return Ok(present(div(
            join(nc, nf, var.as_deref()),
            join(dc, df, var.as_deref()),
        )));
    }
    let (content, factors, changed) = rational_parts(ctx, &target, var.as_deref())?;
    if !quotient && content.is_none() && !changed {
        // Nothing to factor: an echo.
        return Ok(input.clone());
    }
    Ok(join(content, factors, var.as_deref()))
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
fn join(content: Option<Expr>, factors: Vec<Expr>, var: Option<&str>) -> Expr {
    let mut all = Vec::new();
    if let Some(c) = content {
        all.push(c);
    }
    all.extend(factors);
    assemble(all, var)
}

/// The factors as one product in Derive's order (see [`order_factors`]), presented. The product
/// is built in our AST, never from symplex values: symplex distributes a number times a sum,
/// so `2*(2*x + 3*y)` would collapse back to `4*x + 6*y`.
fn assemble(mut factors: Vec<Expr>, var: Option<&str>) -> Expr {
    order_factors(&mut factors, var);
    present(product(factors))
}

/// Derive's factor order (derive-reference §2b check 7): the number first, then the (powers of)
/// linear factors in `var` by descending constant term — `(x + 1)` before `(x - 1)` — and all
/// other factors in the order symplex returned them. Without `var` only the number moves.
fn order_factors(factors: &mut Vec<Expr>, var: Option<&str>) {
    let mut numbers = Vec::new();
    let mut linear: Vec<(Expr, Expr)> = Vec::new();
    let mut rest = Vec::new();
    for factor in factors.drain(..) {
        let constant = var.and_then(|v| linear_constant(&factor, v));
        if is_number(&factor) {
            numbers.push(factor);
        } else if let Some(c) = constant {
            linear.push((c, factor));
        } else {
            rest.push(factor);
        }
    }
    // A stable sort: factors whose constant term is not numeric keep symplex's order.
    linear.sort_by(
        |(a, _), (b, _)| match (numeric_constant(a), numeric_constant(b)) {
            (Some(x), Some(y)) => y.cmp(&x),
            _ => std::cmp::Ordering::Equal,
        },
    );
    factors.extend(numbers);
    factors.extend(linear.into_iter().map(|(_, f)| f));
    factors.extend(rest);
}

/// The constant term when `factor` is a power of a linear factor in `var` (a sum with exactly
/// one `coeff*var` term, or `var` itself, possibly negated); `None` otherwise.
fn linear_constant(factor: &Expr, var: &str) -> Option<Expr> {
    match factor {
        Expr::Node(Head::Pow, args) => match args.as_slice() {
            [base, Expr::Int(m)] if *m >= BigInt::from(1) => linear_constant(base, var),
            _ => None,
        },
        Expr::Sym(name) if name.as_str() == var => Some(int(0)),
        Expr::Node(Head::Neg, args) => match args.as_slice() {
            [inner] => linear_constant(inner, var),
            _ => None,
        },
        Expr::Node(Head::Mul, factors) => {
            let mut var_factor = None;
            for f in factors {
                if contains_var(f, var) {
                    if var_factor.is_some() {
                        return None;
                    }
                    var_factor = Some(f);
                }
            }
            match var_factor {
                Some(Expr::Sym(name)) if name.as_str() == var => Some(int(0)),
                _ => None,
            }
        }
        Expr::Node(Head::Add, terms) => {
            let mut var_terms = terms.iter().filter(|t| contains_var(t, var));
            let (Some(term), None) = (var_terms.next(), var_terms.next()) else {
                return None;
            };
            if !is_linear_term(term, var) {
                return None;
            }
            let rest: Vec<Expr> = terms
                .iter()
                .filter(|t| !contains_var(t, var))
                .cloned()
                .collect();
            Some(match rest.as_slice() {
                [] => int(0),
                [only] => only.clone(),
                _ => Expr::Node(Head::Add, rest),
            })
        }
        _ => None,
    }
}

/// Whether `term` is `coeff * var` with `coeff` free of `var` (degree exactly one in `var`).
fn is_linear_term(term: &Expr, var: &str) -> bool {
    match term {
        Expr::Sym(name) => name.as_str() == var,
        Expr::Node(Head::Neg, args) => {
            matches!(args.as_slice(), [inner] if is_linear_term(inner, var))
        }
        Expr::Node(Head::Mul, factors) => {
            let mut seen = false;
            for factor in factors {
                if contains_var(factor, var) {
                    if seen || !matches!(factor, Expr::Sym(name) if name.as_str() == var) {
                        return false;
                    }
                    seen = true;
                }
            }
            seen
        }
        _ => false,
    }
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

/// The value of a numeric literal `e` (a `Neg` of one counts as negative); `None` otherwise.
fn numeric_constant(e: &Expr) -> Option<BigRational> {
    match e {
        Expr::Int(n) => Some(BigRational::from_integer(n.clone())),
        Expr::Rational(q) => Some(q.clone()),
        Expr::Node(Head::Neg, args) => match args.as_slice() {
            [inner] => numeric_constant(inner).map(|q| -q),
            _ => None,
        },
        _ => None,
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
