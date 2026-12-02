//! Tight implicit multiplication (input-syntax.md §6 level 4b, P3, table column `tight`;
//! implementation-plan P1.5). Word mode; implicit multiplication, with or without a space, binds
//! tighter than `*` and `/`.

use acas_expr::build::*;
use acas_expr::parser::{ImplicitMul, InputMode, ParseContext, parse};
use acas_expr::{Expr, is_normal_form};

fn ctx(implicit_mul: ImplicitMul) -> ParseContext {
    let mut c = ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    };
    c.implicit_mul = implicit_mul;
    c
}

/// Parses in tight mode, and checks the result is in normal form.
fn t(input: &str) -> Expr {
    let e = parse(input, &ctx(ImplicitMul::Tight))
        .unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"));
    assert!(
        is_normal_form(&e),
        "parse({input:?}) not in normal form: {e:?}"
    );
    e
}

/// Parses in normal mode.
fn n(input: &str) -> Expr {
    parse(input, &ctx(ImplicitMul::Normal))
        .unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"))
}

fn a() -> Expr {
    sym("a")
}
fn b() -> Expr {
    sym("b")
}
fn c() -> Expr {
    sym("c")
}
fn x() -> Expr {
    sym("x")
}
fn y() -> Expr {
    sym("y")
}

// ---- §6 table, column `tight` ----

#[test]
fn row1_one_over_2x() {
    assert_eq!(t("1/2x"), div(int(1), mul(vec![int(2), x()])));
}

#[test]
fn row2_space_counts_as_implicit() {
    assert_eq!(t("1/2 x"), div(int(1), mul(vec![int(2), x()])));
}

#[test]
fn row3_explicit_star_keeps_normal_precedence() {
    assert_eq!(t("1/2*x"), mul(vec![div(int(1), int(2)), x()]));
}

#[test]
fn row4_a_over_b_c() {
    // character mode `a/bc`; in word mode written `a/b c`
    assert_eq!(t("a/b c"), div(a(), mul(vec![b(), c()])));
}

#[test]
fn row5_explicit_operators_only() {
    assert_eq!(t("a/b*c"), mul(vec![div(a(), b()), c()]));
}

#[test]
fn row6_power_binds_tighter_than_implicit() {
    assert_eq!(t("2^3x"), mul(vec![pow(int(2), int(3)), x()]));
}

#[test]
fn row7_prefix_minus_binds_tighter_than_implicit() {
    assert_eq!(t("-2x^2"), mul(vec![neg(int(2)), pow(x(), int(2))]));
}

#[test]
fn row8_x_over_2y() {
    assert_eq!(t("x/2y"), div(x(), mul(vec![int(2), y()])));
}

#[test]
fn rows9_10_unchanged() {
    assert_eq!(t("-x^2"), neg(pow(x(), int(2))));
    assert_eq!(t("a - -b"), add(vec![a(), neg(neg(b()))]));
}

// ---- more tight-mode cases ----

#[test]
fn implicit_groups_on_both_sides_of_division() {
    assert_eq!(
        t("2x/3y"),
        div(mul(vec![int(2), x()]), mul(vec![int(3), y()]))
    );
    assert_eq!(
        t("a b/c d"),
        div(mul(vec![a(), b()]), mul(vec![c(), sym("d")]))
    );
    assert_eq!(
        t("2(x+1)/3(x-1)"),
        div(
            mul(vec![int(2), add(vec![x(), int(1)])]),
            mul(vec![int(3), add(vec![x(), neg(int(1))])]),
        )
    );
}

#[test]
fn implicit_group_then_explicit_star() {
    assert_eq!(
        t("1/2x*y"),
        mul(vec![div(int(1), mul(vec![int(2), x()])), y()])
    );
}

#[test]
fn products_stay_flat() {
    assert_eq!(t("a*b c"), mul(vec![a(), b(), c()]));
    assert_eq!(t("a b*c"), mul(vec![a(), b(), c()]));
    assert_eq!(t("x y z"), mul(vec![x(), y(), sym("z")]));
}

#[test]
fn adjacent_numbers_in_a_denominator() {
    assert_eq!(t("1/2 3"), div(int(1), mul(vec![int(2), int(3)])));
}

#[test]
fn power_inside_an_implicit_group() {
    assert_eq!(t("x^2y"), mul(vec![pow(x(), int(2)), y()]));
    assert_eq!(t("1/x^2y"), div(int(1), mul(vec![pow(x(), int(2)), y()])));
}

#[test]
fn sums_and_relations_are_unaffected() {
    assert_eq!(t("2x + 1"), n("2x + 1"));
    assert_eq!(t("2x = 4"), n("2x = 4"));
}

// ---- the setting matters only where implicit multiplication meets / ----

#[test]
fn modes_differ_only_with_division() {
    assert_ne!(t("1/2x"), n("1/2x"));
    for input in [
        "2x", "x y", "1/2*x", "a/b*c", "2^3x", "-2x^2", "x^2y", "2(x+1)",
    ] {
        assert_eq!(t(input), n(input), "{input}");
    }
}
