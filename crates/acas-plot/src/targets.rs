//! Splitting one typed expression into the expressions to plot: a family of curves, a point
//! set, a parametric curve, a region. Each target is an expression that [`crate::classify`]
//! accepts.

use std::collections::BTreeSet;

use acas_expr::{Expr, Head, Name, build, free_variables, substitute};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use num_traits::{Signed, Zero};

use crate::PlotError;
use crate::classify::{all_constant_pairs, is_region_condition};
use crate::eval::rational_value;

/// The expressions to plot for `expr`, in order. A `vector(…)` generator is expanded element by
/// element; a list or matrix is split into one target per element, except a list holding an
/// inequality, a chain or an `and` (one region, kept as typed), a list of constant pairs (one point set)
/// and a 2-element list in at most one variable (one parametric curve or point); anything else
/// is its own target. `iterate(…)`, `iterates(…)`, `solve(…)` and more than 100 targets are
/// refused.
pub fn plot_targets(expr: &Expr) -> Result<Vec<Expr>, PlotError> {
    let targets = split(expr)?;
    if targets.len() > 100 {
        return Err(PlotError::unsupported("more than 100 curves"));
    }
    Ok(targets)
}

/// Splits one expression into its targets: a generator is expanded and its elements split as a
/// list, a list or matrix is split by [`split_list`], `iterate(…)`, `iterates(…)`, `solve(…)` are
/// refused, anything else — a `piecewise(…)` included — is its own target.
fn split(expr: &Expr) -> Result<Vec<Expr>, PlotError> {
    match expr {
        Expr::Node(Head::Fn(name), children) if name.as_str() == "vector" => {
            let elements = expand_vector(children)?;
            split(&Expr::Node(Head::Vector, elements))
        }
        Expr::Node(Head::Fn(name), _)
            if matches!(name.as_str(), "iterate" | "iterates" | "solve") =>
        {
            Err(PlotError::unsupported(name.as_str()))
        }
        Expr::Node(Head::Matrix, rows) => split_list(expr, rows),
        Expr::Node(Head::Vector, items) => split_list(expr, items),
        _ => Ok(vec![expr.clone()]),
    }
}

/// Splits a list (or a matrix's rows) `items` of the original expression `original`: a list
/// holding an inequality, a chain or an `and` is one region target, kept as typed (a matrix stays a
/// matrix) — its conditions must hold together, so splitting it would plot each relation
/// alone; all constant pairs are one point-set target, kept as typed, a 2-element list of
/// non-lists in at most one variable is one target, anything else is split element by element.
fn split_list(original: &Expr, items: &[Expr]) -> Result<Vec<Expr>, PlotError> {
    if items.iter().any(is_region_condition) {
        return Ok(vec![original.clone()]);
    }
    if all_constant_pairs(items) {
        // A point set: one target, drawn as dots.
        return Ok(vec![original.clone()]);
    }
    if items.len() == 2 && !items.iter().any(is_list) {
        let vars: BTreeSet<Name> = items.iter().flat_map(free_variables).collect();
        if vars.len() <= 1 {
            // A parametric curve in the one variable, or a single point.
            return Ok(vec![Expr::Node(Head::Vector, items.to_vec())]);
        }
        return Err(PlotError::unsupported("a vector"));
    }
    let mut targets = Vec::new();
    for item in items {
        targets.extend(split(item)?);
    }
    Ok(targets)
}

/// Whether `expr` is a list or a matrix.
fn is_list(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Vector | Head::Matrix, _))
}

/// The elements of `vector(body, var, …)`: `body` with `var` replaced by each exact value of the
/// range. The n-form `vector(body, var, n)` counts 1..=n; the 4-child form steps by 1.
fn expand_vector(children: &[Expr]) -> Result<Vec<Expr>, PlotError> {
    let [body, Expr::Sym(var), bounds @ ..] = children else {
        return Err(PlotError::unsupported("a malformed vector"));
    };
    let one = || BigRational::from_integer(BigInt::from(1));
    let (a, b, step) = match bounds {
        [n] => (Some(one()), bound_value(n), Some(one())),
        [a, b] => (bound_value(a), bound_value(b), Some(one())),
        [a, b, step] => (bound_value(a), bound_value(b), bound_value(step)),
        _ => return Err(PlotError::unsupported("a malformed vector")),
    };
    let (Some(a), Some(b), Some(step)) = (a, b, step) else {
        return Err(PlotError::unsupported("a vector with non-numeric bounds"));
    };
    if step.is_zero() {
        return Err(PlotError::unsupported("a zero step"));
    }
    let ascending = step.numer().sign() == Sign::Plus;
    let mut values = Vec::new();
    let mut current = a;
    while if ascending {
        current <= b
    } else {
        current >= b
    } {
        if values.len() >= 1000 {
            return Err(PlotError::unsupported(
                "a vector of more than 1000 elements",
            ));
        }
        values.push(current.clone());
        current += &step;
    }
    if values.is_empty() {
        return Err(PlotError::unsupported("an empty vector"));
    }
    Ok(values
        .iter()
        .map(|value| substitute(body, &[(Expr::Sym(var.clone()), value_expr(value))]))
        .collect())
}

/// The exact value of a bound: an `Int`, a `Rational`, a `Decimal` (via [`acas_expr::Decimal::value`]),
/// a quotient of those, or the negation of one.
fn bound_value(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Decimal(d) => d.value(),
        Expr::Node(Head::Neg, cs) if cs.len() == 1 => bound_value(&cs[0]).map(|r| -r),
        _ => rational_value(expr),
    }
}

/// The expression for an exact range value, in normal form: an `Int` for a non-negative integer,
/// a `Rational` otherwise, wrapped in `Neg` when negative (no negative literals).
fn value_expr(value: &BigRational) -> Expr {
    let positive = if value.is_integer() {
        Expr::Int(value.numer().abs())
    } else {
        Expr::Rational(value.abs())
    };
    if value.numer().sign() == Sign::Minus {
        build::neg(positive)
    } else {
        positive
    }
}
