//! The Bessel function of the first kind, `BesselJ(n, z)`: a literal half-integer order within
//! the bound rewrites to its elementary form in `sin(z)` and `cos(z)`, and a negative whole
//! literal order reflects as `J_{-n} = (-1)^n J_n`. The elementary form uses the recurrence
//! `J_{n+1}(z) = (2n/z) J_n(z) - J_{n-1}(z)` from the two base orders `J_{1/2}` and `J_{-1/2}`;
//! the square root of the argument stays `sqrt(z)` in a denominator, never `sqrt(1/z)`, which
//! differs from `1/sqrt(z)` on the negative axis.

use acas_expr::build::{add, div, func, mul, neg, sym};
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::simplify::{numeric_value, rational_literal};

/// The zero rational.
fn zero() -> BigRational {
    BigRational::from_integer(BigInt::from(0))
}

/// The one rational.
fn one() -> BigRational {
    BigRational::from_integer(BigInt::from(1))
}

/// The largest `|2n|` of a half-integer order `n` rewritten to its elementary form: `|n| <= 21/2`.
const MAX_HALF_ORDER_TWICE: i64 = 21;

/// Rewrites every `BesselJ` call in `expr` bottom-up: a literal half-integer order with
/// `|n| <= 21/2` becomes its elementary form in `sin(z)` and `cos(z)`, and a negative whole
/// literal order reflects as `J_{-n} = (-1)^n J_n`. Any other call keeps its shape.
pub(crate) fn rewrite(expr: &Expr) -> Expr {
    expr.map_bottom_up(|node| rewrite_node(&node))
}

/// Rewrites one node: a `BesselJ(n, z)` call whose order is a literal half-integer within the
/// bound or a negative whole number; anything else keeps its shape.
fn rewrite_node(node: &Expr) -> Expr {
    let Expr::Node(Head::Fn(name), children) = node else {
        return node.clone();
    };
    if name.as_str() != "BesselJ" || children.len() != 2 {
        return node.clone();
    }
    let [order, z] = children.as_slice() else {
        return node.clone();
    };
    let Some(value) = numeric_value(order) else {
        return node.clone();
    };
    if value.is_integer() {
        // A negative whole order reflects: J_{-n} = (-1)^n J_n.
        let n = value.to_integer();
        if n.sign() != Sign::Minus {
            return node.clone();
        }
        let k = -n;
        let positive = func(
            "BesselJ",
            vec![
                rational_literal(&BigRational::from_integer(k.clone())),
                z.clone(),
            ],
        );
        if k.bit(0) { neg(positive) } else { positive }
    } else if *value.denom() == BigInt::from(2) {
        // A half-integer order n = p/2 with p odd; |n| <= 21/2 means |p| <= 21.
        let Ok(p) = i64::try_from(value.numer()) else {
            return node.clone();
        };
        if p.abs() > MAX_HALF_ORDER_TWICE {
            return node.clone();
        }
        half_integer_form(p, z)
    } else {
        node.clone()
    }
}

/// A rational function of `z` as the coefficients of `1/z^i`: `coeffs[i]` multiplies `z^(-i)`.
/// The recurrence only ever multiplies by a constant over `z`, so every coefficient list the
/// elementary form produces has this shape.
type Coeffs = Vec<BigRational>;

/// `c/z` times `f`: the coefficients shift up one power of `z` and scale by `c`.
fn mul_c_over_z(f: &Coeffs, c: &BigRational) -> Coeffs {
    let mut result = Vec::with_capacity(f.len() + 1);
    result.push(zero());
    result.extend(f.iter().map(|x| x * c));
    result
}

/// `f - g` coefficient by coefficient, padding the shorter with zeros.
fn sub_coeffs(f: &Coeffs, g: &Coeffs) -> Coeffs {
    let len = f.len().max(g.len());
    (0..len)
        .map(|i| {
            let a = f.get(i).cloned().unwrap_or_default();
            let b = g.get(i).cloned().unwrap_or_default();
            a - b
        })
        .collect()
}

/// The elementary form of `J_{p/2}(z)` for odd `p` with `|p| <= 21`:
/// `sqrt(2/pi) * (P(z)*sin(z) + Q(z)*cos(z)) / sqrt(z)`, where the rational functions `P` and
/// `Q` follow from the recurrence `J_{n+1} = (2n/z) J_n - J_{n-1}` starting at `J_{1/2}`
/// (`P = 1`, `Q = 0`) and `J_{-1/2}` (`P = 0`, `Q = 1`).
fn half_integer_form(p: i64, z: &Expr) -> Expr {
    // Two consecutive orders, as `(2n, P, Q)`: `lo` is the lower order, `hi` the higher.
    let mut lo: (i64, Coeffs, Coeffs) = (-1, vec![zero()], vec![one()]);
    let mut hi: (i64, Coeffs, Coeffs) = (1, vec![one()], vec![zero()]);
    if p >= 1 {
        // Step up: J_{n+1} = (2n/z) J_n - J_{n-1}, with 2n = hi.0.
        while hi.0 < p {
            let c = BigRational::from_integer(BigInt::from(hi.0));
            let next = (
                hi.0 + 2,
                sub_coeffs(&mul_c_over_z(&hi.1, &c), &lo.1),
                sub_coeffs(&mul_c_over_z(&hi.2, &c), &lo.2),
            );
            lo = hi;
            hi = next;
        }
    } else {
        // Step down: J_{n-1} = (2n/z) J_n - J_{n+1}, with 2n = lo.0.
        while lo.0 > p {
            let c = BigRational::from_integer(BigInt::from(lo.0));
            let next = (
                lo.0 - 2,
                sub_coeffs(&mul_c_over_z(&lo.1, &c), &hi.1),
                sub_coeffs(&mul_c_over_z(&lo.2, &c), &hi.2),
            );
            hi = lo;
            lo = next;
        }
    }
    let (_, p_coeffs, q_coeffs) = if p >= 1 { hi } else { lo };
    build_elementary(&p_coeffs, &q_coeffs, z)
}

/// Builds `sqrt(2/pi) * (P(z)*sin(z) + Q(z)*cos(z)) / sqrt(z)` from the coefficient lists:
/// `coeffs[i]` is the coefficient of `sin(z)/z^i` (for `P`) or `cos(z)/z^i` (for `Q`).
fn build_elementary(p_coeffs: &Coeffs, q_coeffs: &Coeffs, z: &Expr) -> Expr {
    let sin_z = func("sin", vec![z.clone()]);
    let cos_z = func("cos", vec![z.clone()]);
    let mut terms = Vec::new();
    for (i, coeff) in p_coeffs.iter().enumerate() {
        if coeff.numer().sign() == Sign::NoSign {
            continue;
        }
        terms.push(coeff_term(coeff, &sin_z, z, i));
    }
    for (i, coeff) in q_coeffs.iter().enumerate() {
        if coeff.numer().sign() == Sign::NoSign {
            continue;
        }
        terms.push(coeff_term(coeff, &cos_z, z, i));
    }
    let sum = add(terms);
    let sqrt_2_over_pi = func("sqrt", vec![div(Expr::Int(BigInt::from(2)), sym("pi"))]);
    let sqrt_z = func("sqrt", vec![z.clone()]);
    div(mul(vec![sqrt_2_over_pi, sum]), sqrt_z)
}

/// One term `coeff * fn(z) / z^i`: the coefficient times the function, divided by `z^i` when
/// `i > 0`.
fn coeff_term(coeff: &BigRational, fn_z: &Expr, z: &Expr, i: usize) -> Expr {
    let base = if *coeff == one() {
        fn_z.clone()
    } else if *coeff == -one() {
        neg(fn_z.clone())
    } else {
        mul(vec![rational_literal(coeff), fn_z.clone()])
    };
    if i == 0 { base } else { div(base, pow_z(z, i)) }
}

/// `z^i` as a power node.
fn pow_z(z: &Expr, i: usize) -> Expr {
    acas_expr::build::pow(z.clone(), Expr::Int(BigInt::from(i)))
}
