//! The presentation pass: Derive's term and factor order, negative coefficients, rational
//! coefficients of quotients and division, and folded derivatives.

use acas_expr::build::*;
use acas_expr::{Expr, is_normal_form};
use acas_symplex::present;
use insta::assert_snapshot;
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
    // A rational coefficient becomes a quotient (rule 8b): −1/2·x → −(x/2).
    assert_eq!(p(mul(vec![neg(half()), x()])), neg(div(x(), int(2))));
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

// ---------------------------------------------------------------- rule 6: Derive's term order
//

fn diff(f: Expr, var: &str, n: u64) -> Expr {
    node(acas_expr::Head::Diff, vec![f, sym(var), int(n)])
}

#[test]
fn a_polynomial_sum_has_descending_powers_and_the_constant_last() {
    // 1 + x² + 2x → x² + 2x + 1
    assert_eq!(
        p(add(vec![int(1), pow(x(), int(2)), mul(vec![int(2), x()])])),
        add(vec![pow(x(), int(2)), mul(vec![int(2), x()]), int(1)])
    );
    // −1 + x² → x² − 1
    assert_eq!(
        p(add(vec![neg(int(1)), pow(x(), int(2))])),
        add(vec![pow(x(), int(2)), neg(int(1))])
    );
    // 1 + x → x + 1
    assert_eq!(p(add(vec![int(1), x()])), add(vec![x(), int(1)]));
}

#[test]
fn several_variables_are_ordered_lexicographically_by_name() {
    // y² + 3 + x·y + x³ → x³ + x·y + y² + 3
    assert_eq!(
        p(add(vec![
            pow(y(), int(2)),
            int(3),
            mul(vec![x(), y()]),
            pow(x(), int(3)),
        ])),
        add(vec![
            pow(x(), int(3)),
            mul(vec![x(), y()]),
            pow(y(), int(2)),
            int(3),
        ])
    );
    // x² + 2xy + 2x + y² + 2y + 1 is already in order.
    let ordered = add(vec![
        pow(x(), int(2)),
        mul(vec![int(2), x(), y()]),
        mul(vec![int(2), x()]),
        pow(y(), int(2)),
        mul(vec![int(2), y()]),
        int(1),
    ]);
    assert_eq!(p(ordered.clone()), ordered);
}

#[test]
fn the_typed_order_of_names_does_not_matter() {
    // b² + 4 + 2·b·a + a² → a² + 2·a·b + b² + 4
    let (a, b) = (sym("a"), sym("b"));
    assert_eq!(
        p(add(vec![
            pow(b.clone(), int(2)),
            int(4),
            mul(vec![int(2), b.clone(), a.clone()]),
            pow(a.clone(), int(2)),
        ])),
        add(vec![
            pow(a.clone(), int(2)),
            mul(vec![int(2), a, b.clone()]),
            pow(b, int(2)),
            int(4),
        ])
    );
}

#[test]
fn coefficients_and_signs_come_along_with_their_terms() {
    // c + a·x² + b·x → a·x² + b·x + c
    let (a, b, c) = (sym("a"), sym("b"), sym("c"));
    assert_eq!(
        p(add(vec![
            c.clone(),
            mul(vec![a.clone(), pow(x(), int(2))]),
            mul(vec![b.clone(), x()]),
        ])),
        add(vec![mul(vec![a, pow(x(), int(2))]), mul(vec![b, x()]), c])
    );
    // −y³ + 3·x·y → 3·x·y − y³
    assert_eq!(
        p(add(vec![
            neg(pow(y(), int(3))),
            mul(vec![int(3), x(), y()]),
        ])),
        add(vec![mul(vec![int(3), x(), y()]), neg(pow(y(), int(3)))])
    );
    // 1/2 + 1/2·x → x/2 + 1/2 (rule 8b)
    assert_eq!(
        p(add(vec![half(), mul(vec![half(), x()])])),
        add(vec![div(x(), int(2)), half()])
    );
    // A leading negative quotient term reads −x^2/8, as typed: the minus goes
    // on the numerator, so the canonical text is `-x^2/8 + 3*x/4 + 3/8`. (With only two
    // terms it would read `3*x/4 - x^2/8`.)
    assert_eq!(
        p(add(vec![
            rational(3, 8),
            mul(vec![rational(3, 4), x()]),
            mul(vec![neg(rational(1, 8)), pow(x(), int(2))]),
        ])),
        add(vec![
            div(neg(pow(x(), int(2))), int(8)),
            div(mul(vec![int(3), x()]), int(4)),
            rational(3, 8),
        ])
    );
}

// Two terms with only the first negative read `positive − negative`; otherwise a leading
// minus stays.

#[test]
fn two_terms_read_positive_minus_negative() {
    // 5 − x, 1 − x², y − x stay as Derive writes them.
    let cases = vec![
        add(vec![int(5), neg(x())]),
        add(vec![int(1), neg(pow(x(), int(2)))]),
        add(vec![y(), neg(x())]),
    ];
    for e in cases {
        assert_eq!(p(e.clone()), e);
    }
    // −x + 5 → 5 − x
    assert_eq!(p(add(vec![neg(x()), int(5)])), add(vec![int(5), neg(x())]));
}

#[test]
fn three_terms_keep_a_leading_minus() {
    // 2x + 1 − x² → −x² + 2x + 1
    assert_eq!(
        p(add(vec![
            mul(vec![int(2), x()]),
            int(1),
            neg(pow(x(), int(2))),
        ])),
        add(vec![neg(pow(x(), int(2))), mul(vec![int(2), x()]), int(1)])
    );
    // 1 − 2x − x² → −x² − 2x + 1
    assert_eq!(
        p(add(vec![
            int(1),
            neg(mul(vec![int(2), x()])),
            neg(pow(x(), int(2))),
        ])),
        add(vec![
            neg(pow(x(), int(2))),
            neg(mul(vec![int(2), x()])),
            int(1)
        ])
    );
}

#[test]
fn two_negative_terms_keep_their_order() {
    // −x − 1 stays; −1 − x → −x − 1.
    let e = add(vec![neg(x()), neg(int(1))]);
    assert_eq!(p(e.clone()), e);
    assert_eq!(p(add(vec![neg(int(1)), neg(x())])), e);
}

#[test]
fn the_two_term_rule_applies_to_other_sums_too() {
    // −sin(x) + 1 → 1 − sin(x).
    let sin = func("sin", vec![x()]);
    assert_eq!(
        p(add(vec![neg(sin.clone()), int(1)])),
        add(vec![int(1), neg(sin)])
    );
}

#[test]
fn in_other_sums_constants_come_last() {
    // Rule 6d: 1 + sin(x) → sin(x) + 1.
    let sin = func("sin", vec![x()]);
    assert_eq!(
        p(add(vec![int(1), sin.clone()])),
        add(vec![sin.clone(), int(1)])
    );
    // 1 + 1/x → 1/x + 1; 1 + sqrt(x) → sqrt(x) + 1; 1 + 2*pi*x → 2*pi*x + 1
    assert_eq!(
        p(add(vec![int(1), div(int(1), x())])),
        add(vec![div(int(1), x()), int(1)])
    );
    assert_eq!(
        p(add(vec![int(1), pow(x(), half())])),
        add(vec![func("sqrt", vec![x()]), int(1)])
    );
    let two_pi_x = mul(vec![int(2), sym("pi"), x()]);
    assert_eq!(
        p(add(vec![int(1), two_pi_x.clone()])),
        add(vec![two_pi_x, int(1)])
    );
}

#[test]
fn in_other_sums_polynomial_terms_follow_the_other_terms() {
    // Expand of (x + 1)^2/(x - 1) is 4/(x - 1) + x + 3.
    let frac = div(int(4), add(vec![x(), neg(int(1))]));
    assert_eq!(
        p(add(vec![int(3), x(), frac.clone()])),
        add(vec![frac.clone(), x(), int(3)])
    );
    // sin(x) + pi*x keeps sin(x) first (pi*x is not a monomial: pi is a constant).
    let sin = func("sin", vec![x()]);
    let pi_x = mul(vec![sym("pi"), x()]);
    assert_eq!(
        p(add(vec![sin.clone(), pi_x.clone()])),
        add(vec![sin, pi_x])
    );
    // The polynomial terms keep their order among themselves: 1 + x + x^2 + sin(x)
    // → sin(x) + x^2 + x + 1.
    let sin = func("sin", vec![x()]);
    assert_eq!(
        p(add(vec![int(1), x(), pow(x(), int(2)), sin.clone()])),
        add(vec![sin, pow(x(), int(2)), x(), int(1)])
    );
}

#[test]
fn a_numeric_factor_is_a_coefficient_for_the_term_order() {
    // x^2 + sqrt(2)*x + 1 keeps the term order; sqrt(2) is a coefficient.
    let s2x = mul(vec![func("sqrt", vec![int(2)]), x()]);
    assert_eq!(
        p(add(vec![s2x.clone(), pow(x(), int(2)), int(1)])),
        add(vec![pow(x(), int(2)), s2x, int(1)])
    );
    // 2^(1/3)*x likewise: x^2 + 2^(1/3)*x + 2^(2/3).
    let c = pow(int(2), rational(1, 3));
    let cx = mul(vec![c.clone(), x()]);
    let c2 = pow(int(2), rational(2, 3));
    assert_eq!(
        p(add(vec![cx.clone(), pow(x(), int(2)), c2.clone()])),
        add(vec![pow(x(), int(2)), cx, c2])
    );
}

#[test]
fn a_negative_rational_reads_as_typed() {
    // `-1/2` as the parser reads it (and Derive shows it): the minus on the numerator, not
    // `-(1/2)`.
    assert_eq!(p(neg(half())), div(neg(int(1)), int(2)));
    assert_eq!(p(neg(rational(3, 4))), div(neg(int(3)), int(4)));
    // An exponent keeps rule 2/4's handling: x^(-1/2) → 1/sqrt(x).
    assert_eq!(
        p(pow(x(), neg(half()))),
        div(int(1), func("sqrt", vec![x()]))
    );
}

#[test]
fn among_real_constants_radicals_come_before_numbers() {
    // EIGENVALUES gives sqrt(33)/2 + 5/2 and 5/2 - sqrt(33)/2; the monic
    // factor x + sqrt(5)/2 - 1/2 likewise.
    let s33 = func("sqrt", vec![int(33)]);
    assert_eq!(
        p(add(vec![rational(5, 2), mul(vec![half(), s33.clone()])])),
        add(vec![div(s33.clone(), int(2)), rational(5, 2)])
    );
    // Two terms with only the first negative are swapped.
    assert_eq!(
        p(add(vec![
            rational(5, 2),
            mul(vec![neg(half()), s33.clone()])
        ])),
        add(vec![rational(5, 2), neg(div(s33, int(2)))])
    );
}

#[test]
fn a_complex_constant_reads_real_part_then_imaginary_part() {
    // x + 1 + sqrt(3)*i, from symplex's 1 + x + sqrt(3)*i.
    let im = mul(vec![func("sqrt", vec![int(3)]), sym("i")]);
    assert_eq!(
        p(add(vec![int(1), x(), im.clone()])),
        add(vec![x(), int(1), im.clone()])
    );
    // A purely numeric value keeps 1 + sqrt(3)*i, also from sqrt(3)*i + 1.
    assert_eq!(p(add(vec![im.clone(), int(1)])), add(vec![int(1), im]));
}

#[test]
fn a_sum_of_constants_keeps_its_order() {
    // 1 + pi → pi + 1: an irrational constant before a number.
    assert_eq!(
        p(add(vec![int(1), sym("pi")])),
        add(vec![sym("pi"), int(1)])
    );
    // 1 + sqrt(2) → sqrt(2) + 1.
    assert_eq!(
        p(add(vec![int(1), func("sqrt", vec![int(2)])])),
        add(vec![func("sqrt", vec![int(2)]), int(1)])
    );
    // e^x + x stays (e^x is not a polynomial term, x is).
    let e = add(vec![pow(sym("e"), x()), x()]);
    assert_eq!(p(e.clone()), e);
}

#[test]
fn ordering_applies_inside_other_nodes() {
    // 1/(1 + x) → 1/(x + 1); sin(1 + x) → sin(x + 1)
    assert_eq!(
        p(pow(add(vec![int(1), x()]), neg(int(1)))),
        div(int(1), add(vec![x(), int(1)]))
    );
    assert_eq!(
        p(func("sin", vec![add(vec![int(1), x()])])),
        func("sin", vec![add(vec![x(), int(1)])])
    );
}

// ---------------------------------------------------------------- rule 7: factor order

#[test]
fn monomial_factors_are_the_number_then_the_names() {
    let (a, b) = (sym("a"), sym("b"));
    assert_eq!(
        p(mul(vec![int(2), b.clone(), a.clone()])),
        mul(vec![int(2), a.clone(), b.clone()])
    );
    assert_eq!(p(mul(vec![y(), x()])), mul(vec![x(), y()]));
    assert_eq!(
        p(mul(vec![pow(y(), int(2)), int(3), x()])),
        mul(vec![int(3), x(), pow(y(), int(2))])
    );
}

#[test]
fn other_products_keep_their_order() {
    let e = mul(vec![pow(sym("e"), x()), func("ln", vec![x()])]);
    assert_eq!(p(e.clone()), e);
    let e = mul(vec![int(2), func("sqrt", vec![int(2)])]);
    assert_eq!(p(e.clone()), e);
}

// ---------------------------------------------------------------- rule 8: rational coefficients

#[test]
fn a_rational_coefficient_of_a_quotient_splits() {
    // −1/2·x⁻² → −1/(2·x²)
    assert_eq!(
        p(mul(vec![neg(half()), pow(x(), neg(int(2)))])),
        neg(div(int(1), mul(vec![int(2), pow(x(), int(2))])))
    );
    // 1/2·x·y⁻¹ → x/(2·y)
    assert_eq!(
        p(mul(vec![half(), x(), pow(y(), neg(int(1)))])),
        div(x(), mul(vec![int(2), y()]))
    );
    // 3/4·y⁻¹ → 3/(4·y)
    assert_eq!(
        p(mul(vec![rational(3, 4), pow(y(), neg(int(1)))])),
        div(int(3), mul(vec![int(4), y()]))
    );
}

#[test]
fn a_rational_coefficient_becomes_a_quotient() {
    // Rule 8b: Derive writes x^3/3, n*(n + 1)/2, sqrt(3)*i/2.
    assert_eq!(p(mul(vec![half(), x()])), div(x(), int(2)));
    assert_eq!(
        p(mul(vec![rational(3, 4), x()])),
        div(mul(vec![int(3), x()]), int(4))
    );
    assert_eq!(
        p(mul(vec![rational(1, 3), pow(x(), int(3))])),
        div(pow(x(), int(3)), int(3))
    );
    let sqrt3_i = mul(vec![func("sqrt", vec![int(3)]), sym("i")]);
    assert_eq!(
        p(mul(vec![half(), func("sqrt", vec![int(3)]), sym("i")])),
        div(sqrt3_i, int(2))
    );
    // A negative coefficient: -1/6*x^3 → -(x^3/6).
    assert_eq!(
        p(mul(vec![rational(-1, 6), pow(x(), int(3))])),
        neg(div(pow(x(), int(3)), int(6)))
    );
    // A number alone stays a number.
    assert_eq!(p(half()), half());
}

#[test]
fn quotient_terms_keep_the_polynomial_order() {
    // TAYLOR(SIN(x), x, 0, 5) is x^5/120 - x^3/6 + x; x^3/6 still counts as a
    // monomial for rule 6.
    let sum = add(vec![
        x(),
        mul(vec![rational(-1, 6), pow(x(), int(3))]),
        mul(vec![rational(1, 120), pow(x(), int(5))]),
    ]);
    assert_eq!(
        p(sum),
        add(vec![
            div(pow(x(), int(5)), int(120)),
            neg(div(pow(x(), int(3)), int(6))),
            x(),
        ])
    );
}

// ---------------------------------------------------------------- rule 9: derivatives

#[test]
fn nested_derivatives_fold() {
    let f = call("f", vec![x()]);
    assert_eq!(
        p(diff(diff(f.clone(), "x", 1), "x", 1)),
        diff(f.clone(), "x", 2)
    );
    assert_eq!(
        p(diff(diff(diff(f.clone(), "x", 1), "x", 1), "x", 1)),
        diff(f.clone(), "x", 3)
    );
    assert_eq!(
        p(diff(diff(f.clone(), "x", 2), "x", 1)),
        diff(f.clone(), "x", 3)
    );
}

#[test]
fn nested_derivatives_fold_up_to_the_engine_order_cap_and_no_further() {
    let f = call("f", vec![x()]);
    // 500 + 500 = 1000 is the cap itself: it folds.
    assert_eq!(
        p(diff(diff(f.clone(), "x", 500), "x", 500)),
        diff(f.clone(), "x", 1000)
    );
    // One more would give an order the engine refuses: the nesting stays, and the value too.
    let over = diff(diff(f.clone(), "x", 501), "x", 500);
    assert_eq!(p(over.clone()), over);
    let two_thousand = diff(diff(f, "x", 1000), "x", 1000);
    assert_eq!(p(two_thousand.clone()), two_thousand);
}

#[test]
fn derivatives_in_different_variables_stay_nested() {
    let f = call("f", vec![x(), y()]);
    let e = diff(diff(f, "y", 1), "x", 1);
    assert_eq!(p(e.clone()), e);
}

#[test]
fn the_new_rules_are_idempotent() {
    let cases = vec![
        add(vec![int(1), pow(x(), int(2)), mul(vec![int(2), x()])]),
        mul(vec![int(2), sym("b"), sym("a")]),
        mul(vec![neg(half()), pow(x(), neg(int(2)))]),
        diff(diff(call("f", vec![x()]), "x", 1), "x", 1),
        add(vec![neg(x()), int(5)]),
    ];
    for e in cases {
        let once = present(e);
        assert_eq!(present(once.clone()), once);
    }
}

/// One line per case, `input  =>  presented`, both as canonical text.
#[test]
fn a_presentation_corpus() {
    let f = call("f", vec![x()]);
    let cases: Vec<Expr> = vec![
        add(vec![int(1), pow(x(), int(2)), mul(vec![int(2), x()])]),
        add(vec![neg(x()), int(5)]),
        mul(vec![int(2), sym("b"), sym("a")]),
        mul(vec![neg(half()), pow(x(), neg(int(2)))]),
        add(vec![rational(1, 2), x()]),
        diff(diff(f.clone(), "x", 1), "x", 1),
        diff(diff(f.clone(), "x", 500), "x", 500),
        diff(diff(f, "x", 1000), "x", 1000),
        node(acas_expr::Head::Opaque("Piecewise".into()), vec![x()]),
    ];
    let lines: Vec<String> = cases
        .into_iter()
        .map(|e| {
            let before = acas_expr::print_canonical(&e);
            format!("{before}  =>  {}", acas_expr::print_canonical(&present(e)))
        })
        .collect();
    assert_snapshot!(lines.join("\n"), @"
    1 + x^2 + 2*x  =>  x^2 + 2*x + 1
    -x + 5  =>  5 - x
    2*b*a  =>  2*a*b
    -(1/2)*x^-2  =>  -(1/(2*x^2))
    1/2 + x  =>  x + 1/2
    diff(diff(f(x), x), x)  =>  diff(f(x), x, 2)
    diff(diff(f(x), x, 500), x, 500)  =>  diff(f(x), x, 1000)
    diff(diff(f(x), x, 1000), x, 1000)  =>  diff(diff(f(x), x, 1000), x, 1000)
    Piecewise(x)  =>  Piecewise(x)
    ");
}
