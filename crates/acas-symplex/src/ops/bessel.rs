//! The Bessel function of the first kind, `BesselJ(n, z)`: a literal half-integer order within
//! the bound rewrites to its elementary form in `sin(z)` and `cos(z)`, and a negative whole
//! literal order reflects as `J_{-n} = (-1)^n J_n`. The elementary form uses the recurrence
//! `J_{n+1}(z) = (2n/z) J_n(z) - J_{n-1}(z)` from the two base orders `J_{1/2}` and `J_{-1/2}`;
//! the square root of the argument stays `sqrt(z)` in a denominator, never `sqrt(1/z)`, which
//! differs from `1/sqrt(z)` on the negative axis.

use std::borrow::Cow;

use acas_expr::build::{add, div, func, mul, neg, pow, sym};
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::simplify::{numeric_value, rational_literal};

fn one() -> BigRational {
    BigRational::from_integer(BigInt::from(1))
}

/// The largest `|2n|` of a half-integer order `n` rewritten to its elementary form: `|n| <= 21/2`.
const MAX_HALF_ORDER_TWICE: i64 = 21;

/// What [`rewrite`] does with a positive half-integer order of an argument that is not zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PositiveHalfOrders {
    /// The order takes its elementary form.
    Elementary,
    /// The call stays: its elementary form is 0/0 where the argument vanishes, so solving
    /// that form loses the root there.
    Kept,
}

/// Rewrites every `BesselJ` call in `expr` bottom-up; a call outside the cases of the module
/// documentation keeps its shape.
pub(crate) fn rewrite(expr: &Expr, positive_half_orders: PositiveHalfOrders) -> Cow<'_, Expr> {
    // Every simplification runs this, so a tree without the function is not rebuilt.
    let is_bessel =
        |node: &Expr| matches!(node, Expr::Node(Head::Fn(name), _) if name.as_str() == "BesselJ");
    if !expr.any(is_bessel) {
        return Cow::Borrowed(expr);
    }
    Cow::Owned(expr.map_bottom_up(|node| rewrite_node(&node, positive_half_orders).unwrap_or(node)))
}

/// The rewritten form of one node; `None` when it keeps its shape.
fn rewrite_node(node: &Expr, positive_half_orders: PositiveHalfOrders) -> Option<Expr> {
    let Expr::Node(Head::Fn(name), children) = node else {
        return None;
    };
    let [order, z] = children.as_slice() else {
        return None;
    };
    if name.as_str() != "BesselJ" {
        return None;
    }
    let value = numeric_value(order)?;
    if value.is_integer() {
        // A negative whole order reflects: J_{-n} = (-1)^n J_n.
        let n = value.to_integer();
        if n.sign() != Sign::Minus {
            return None;
        }
        let k = -n;
        let odd = k.bit(0);
        let positive = func(
            "BesselJ",
            vec![rational_literal(&BigRational::from_integer(k)), z.clone()],
        );
        return Some(if odd { neg(positive) } else { positive });
    }
    // A half-integer order n = p/2 with p odd.
    if *value.denom() != BigInt::from(2) {
        return None;
    }
    let p = i64::try_from(value.numer()).ok()?;
    if p.abs() > MAX_HALF_ORDER_TWICE {
        return None;
    }
    // A positive order vanishes at zero, where the elementary form is 0/0.
    if p > 0 && is_zero_number(z) {
        return Some(Expr::Int(BigInt::from(0)));
    }
    if p > 0 && positive_half_orders == PositiveHalfOrders::Kept {
        return None;
    }
    Some(half_integer_form(p, z))
}

/// Whether `z` is a number, or a sum of numbers, equal to zero.
fn is_zero_number(z: &Expr) -> bool {
    let value = match z {
        Expr::Node(Head::Add, terms) => terms.iter().map(numeric_value).sum(),
        _ => numeric_value(z),
    };
    value == Some(BigRational::default())
}

/// A rational function of `z` as the coefficients of `1/z^i`: `coeffs[i]` multiplies `z^(-i)`.
/// The recurrence only ever multiplies by a constant over `z`, so every coefficient list the
/// elementary form produces has this shape.
type Coeffs = Vec<BigRational>;

/// The elementary form of one order of the recurrence: `twice` is `2n`, and `p_coeffs` /
/// `q_coeffs` are its `P` / `Q` coefficient lists.
struct OrderForm {
    twice: i64,
    p_coeffs: Coeffs,
    q_coeffs: Coeffs,
}

/// `c/z` times `f`: the coefficients shift up one power of `z` and scale by `c`.
fn mul_c_over_z(f: &Coeffs, c: &BigRational) -> Coeffs {
    let mut result = Vec::with_capacity(f.len() + 1);
    result.push(BigRational::default());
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

/// One step of the recurrence: the order `dir` past `pivot` is `(2n/z)` times `pivot` minus
/// `other`, with `2n = pivot.twice`, applied to the `P` and `Q` lists alike.
fn step(pivot: &OrderForm, other: &OrderForm, dir: i64) -> OrderForm {
    let c = BigRational::from_integer(BigInt::from(pivot.twice));
    OrderForm {
        twice: pivot.twice + dir,
        p_coeffs: sub_coeffs(&mul_c_over_z(&pivot.p_coeffs, &c), &other.p_coeffs),
        q_coeffs: sub_coeffs(&mul_c_over_z(&pivot.q_coeffs, &c), &other.q_coeffs),
    }
}

/// The elementary form of `J_{p/2}(z)` for odd `p` with `|p| <= 21`:
/// `sqrt(2/pi) * (P(z)*sin(z) + Q(z)*cos(z)) / sqrt(z)`, where the rational functions `P` and
/// `Q` follow from the recurrence `J_{n+1} = (2n/z) J_n - J_{n-1}` starting at `J_{1/2}`
/// (`P = 1`, `Q = 0`) and `J_{-1/2}` (`P = 0`, `Q = 1`).
fn half_integer_form(p: i64, z: &Expr) -> Expr {
    let lo = OrderForm {
        twice: -1,
        p_coeffs: vec![BigRational::default()],
        q_coeffs: vec![one()],
    };
    let hi = OrderForm {
        twice: 1,
        p_coeffs: vec![one()],
        q_coeffs: vec![BigRational::default()],
    };
    // The recurrence runs up from the pair of base orders, or down from it: `J_{n+1}` and
    // `J_{n-1}` are both `(2n/z) J_n` minus the other one.
    let (mut previous, mut current, direction) = if p >= 1 { (lo, hi, 2) } else { (hi, lo, -2) };
    while current.twice != p {
        let next = step(&current, &previous, direction);
        previous = current;
        current = next;
    }
    build_elementary(&current.p_coeffs, &current.q_coeffs, z)
}

/// Builds `sqrt(2/pi) * (P(z)*sin(z) + Q(z)*cos(z)) / sqrt(z)` from the coefficient lists.
fn build_elementary(p_coeffs: &Coeffs, q_coeffs: &Coeffs, z: &Expr) -> Expr {
    let sin_z = func("sin", vec![z.clone()]);
    let cos_z = func("cos", vec![z.clone()]);
    let mut terms = Vec::new();
    for (coeffs, fn_z) in [(p_coeffs, &sin_z), (q_coeffs, &cos_z)] {
        for (i, coeff) in coeffs.iter().enumerate() {
            if coeff.numer().sign() == Sign::NoSign {
                continue;
            }
            terms.push(coeff_term(coeff, fn_z, z, i));
        }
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
    // An unsolved equation shows these terms unsimplified, so no `z^1` is written.
    match i {
        0 => base,
        1 => div(base, z.clone()),
        _ => div(base, pow(z.clone(), Expr::Int(BigInt::from(i)))),
    }
}
