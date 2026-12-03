//! The presentation pass (implementation-plan P2.5; research/spike-s1-symplex.md §6).
//! Owner decision 2026-12-04: the plan's three rules plus negative coefficients and division.

use acas_expr::build::*;
use acas_expr::{Expr, is_normal_form};
use acas_symplex::present;
use num_bigint::BigInt;
use num_rational::BigRational;

fn rational(p: i64, q: i64) -> Expr {
    Expr::Rational(BigRational::new(BigInt::from(p), BigInt::from(q)))
}

fn half() -> Expr {
    rational(1, 2)
}

fn x() -> Expr {
    sym("x")
}

fn y() -> Expr {
    sym("y")
}

/// Presents and checks the result is still in normal form (apart from rationals, which only the
/// engine produces).
fn p(e: Expr) -> Expr {
    let out = present(e);
    assert!(
        is_normal_form(&strip_rationals(&out)),
        "not normal form: {out:?}"
    );
    out
}

/// Replaces every rational by a symbol, so `is_normal_form` can check the rest of the tree.
fn strip_rationals(e: &Expr) -> Expr {
    match e {
        Expr::Rational(_) => sym("q"),
        Expr::Node(h, children) => {
            Expr::Node(h.clone(), children.iter().map(strip_rationals).collect())
        }
        other => other.clone(),
    }
}

// ---------------------------------------------------------------- unchanged

#[test]
fn plain_expressions_are_unchanged() {
    let cases = vec![
        x(),
        int(3),
        half(),
        add(vec![x(), int(1)]),
        add(vec![x(), neg(y())]),
        mul(vec![int(2), x()]),
        pow(x(), int(2)),
        func("sin", vec![x()]),
        neg(x()),
    ];
    for e in cases {
        assert_eq!(p(e.clone()), e);
    }
}

// ---------------------------------------------------------------- rule 1: exp

#[test]
fn exp_becomes_a_power_of_e() {
    assert_eq!(p(func("exp", vec![x()])), pow(sym("e"), x()));
    assert_eq!(
        p(func("exp", vec![mul(vec![int(2), x()])])),
        pow(sym("e"), mul(vec![int(2), x()]))
    );
}

// ---------------------------------------------------------------- rule 2: sqrt

#[test]
fn half_power_becomes_sqrt() {
    assert_eq!(p(pow(x(), half())), func("sqrt", vec![x()]));
    assert_eq!(
        p(pow(add(vec![x(), int(1)]), half())),
        func("sqrt", vec![add(vec![x(), int(1)])])
    );
}

#[test]
fn other_rational_powers_stay() {
    assert_eq!(p(pow(x(), rational(1, 3))), pow(x(), rational(1, 3)));
    assert_eq!(p(pow(x(), rational(3, 2))), pow(x(), rational(3, 2)));
}

// ---------------------------------------------------------------- rule 3: negative coefficients

#[test]
fn minus_one_coefficient_is_a_negation() {
    assert_eq!(p(mul(vec![neg(int(1)), x()])), neg(x()));
    assert_eq!(
        p(mul(vec![neg(int(1)), x(), y()])),
        neg(mul(vec![x(), y()]))
    );
}

#[test]
fn negative_coefficient_is_a_negated_product() {
    assert_eq!(p(mul(vec![neg(int(2)), x()])), neg(mul(vec![int(2), x()])));
    assert_eq!(p(mul(vec![neg(half()), x()])), neg(mul(vec![half(), x()])));
}

#[test]
fn subtraction_from_symplex_reads_as_subtraction() {
    // a + (−1)·b → a − b, i.e. Add[a, Neg b].
    assert_eq!(
        p(add(vec![sym("a"), mul(vec![neg(int(1)), sym("b")])])),
        add(vec![sym("a"), neg(sym("b"))])
    );
    // x² − 2x + 1
    assert_eq!(
        p(add(vec![
            pow(x(), int(2)),
            mul(vec![neg(int(2)), x()]),
            int(1)
        ])),
        add(vec![pow(x(), int(2)), neg(mul(vec![int(2), x()])), int(1)])
    );
}

// ---------------------------------------------------------------- rule 4: division

#[test]
fn inverse_is_one_over() {
    assert_eq!(p(pow(x(), neg(int(1)))), div(int(1), x()));
}

#[test]
fn negative_power_is_one_over_the_positive_power() {
    assert_eq!(p(pow(x(), neg(int(2)))), div(int(1), pow(x(), int(2))));
}

#[test]
fn product_with_an_inverse_is_a_quotient() {
    assert_eq!(
        p(mul(vec![sym("a"), pow(sym("b"), neg(int(1)))])),
        div(sym("a"), sym("b"))
    );
    assert_eq!(
        p(mul(vec![
            int(2),
            sym("a"),
            pow(sym("b"), neg(int(1))),
            pow(sym("c"), neg(int(2)))
        ])),
        div(
            mul(vec![int(2), sym("a")]),
            mul(vec![sym("b"), pow(sym("c"), int(2))])
        )
    );
}

#[test]
fn one_over_a_sum() {
    // symplex gives 1/(x²+1) as (x²+1)^(−1).
    let d = add(vec![pow(x(), int(2)), int(1)]);
    assert_eq!(p(pow(d.clone(), neg(int(1)))), div(int(1), d));
}

#[test]
fn negative_half_power_is_one_over_sqrt() {
    assert_eq!(
        p(pow(x(), neg(half()))),
        div(int(1), func("sqrt", vec![x()]))
    );
}

#[test]
fn negative_quotient() {
    // (−1)·a·b⁻¹ → −(a/b)
    assert_eq!(
        p(mul(vec![neg(int(1)), sym("a"), pow(sym("b"), neg(int(1)))])),
        neg(div(sym("a"), sym("b")))
    );
    // (−3)·b⁻¹ → −(3/b)
    assert_eq!(
        p(mul(vec![neg(int(3)), pow(sym("b"), neg(int(1)))])),
        neg(div(int(3), sym("b")))
    );
}

#[test]
fn sin_over_x() {
    assert_eq!(
        p(mul(vec![func("sin", vec![x()]), pow(x(), neg(int(1)))])),
        div(func("sin", vec![x()]), x())
    );
}

// ---------------------------------------------------------------- nesting

#[test]
fn rules_apply_at_every_depth() {
    // sin(exp(x)) and a relation whose side has a negative coefficient.
    assert_eq!(
        p(func("sin", vec![func("exp", vec![x()])])),
        func("sin", vec![pow(sym("e"), x())])
    );
    assert_eq!(p(eq(y(), mul(vec![neg(int(1)), x()]))), eq(y(), neg(x())));
    assert_eq!(
        p(pow(pow(x(), half()), neg(int(1)))),
        div(int(1), func("sqrt", vec![x()]))
    );
}

#[test]
fn present_is_idempotent() {
    let cases = vec![
        add(vec![sym("a"), mul(vec![neg(int(1)), sym("b")])]),
        mul(vec![neg(int(2)), x(), pow(y(), neg(int(1)))]),
        pow(x(), neg(half())),
        func("exp", vec![pow(x(), half())]),
    ];
    for e in cases {
        let once = present(e);
        assert_eq!(present(once.clone()), once);
    }
}
