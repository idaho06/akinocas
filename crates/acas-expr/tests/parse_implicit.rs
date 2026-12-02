//! Implicit multiplication in normal mode (input-syntax.md M1–M3, P3, §4, §6 column `normal`;
//! implementation-plan P1.4). Word mode, so every name is one variable and no name is a function
//! yet; character-mode splitting (P1.6) and function application (P1.7) come later.

use acas_expr::build::*;
use acas_expr::parser::{ImplicitMul, InputMode, ParseContext, parse};
use acas_expr::{Expr, ParseErrorKind, is_normal_form};

/// Word mode, normal implicit multiplication (the default).
fn ctx() -> ParseContext {
    ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    }
}

fn p(input: &str) -> Expr {
    let e = parse(input, &ctx()).unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"));
    assert!(
        is_normal_form(&e),
        "parse({input:?}) not in normal form: {e:?}"
    );
    e
}

fn x() -> Expr {
    sym("x")
}
fn y() -> Expr {
    sym("y")
}

#[test]
fn normal_mode_is_the_default() {
    assert_eq!(ParseContext::default().implicit_mul, ImplicitMul::Normal);
}

// ---- M1: which tokens juxtapose ----

#[test]
fn m1_number_then_name() {
    assert_eq!(p("2x"), mul(vec![int(2), x()]));
    assert_eq!(p("2 x"), mul(vec![int(2), x()]));
    assert_eq!(p("1.5x"), mul(vec![dec(15, -1), x()]));
    assert_eq!(p("2e3x"), mul(vec![dec(2, 3), x()]));
}

#[test]
fn m1_name_then_name() {
    assert_eq!(p("x y"), mul(vec![x(), y()]));
    assert_eq!(p("rate time"), mul(vec![sym("rate"), sym("time")]));
}

#[test]
fn m1_name_then_number() {
    assert_eq!(p("x 2"), mul(vec![x(), int(2)]));
}

#[test]
fn m1_operand_then_parenthesis() {
    // §5 table rows 1, 3, 4 (no function defined)
    assert_eq!(p("f(x+1)"), mul(vec![sym("f"), add(vec![x(), int(1)])]));
    assert_eq!(p("x(x+1)"), mul(vec![x(), add(vec![x(), int(1)])]));
    assert_eq!(
        p("2(x+1)(x-1)"),
        mul(vec![
            int(2),
            add(vec![x(), int(1)]),
            add(vec![x(), neg(int(1))]),
        ])
    );
}

#[test]
fn m1_parenthesis_then_operand() {
    assert_eq!(p("(x+1)2"), mul(vec![add(vec![x(), int(1)]), int(2)]));
    assert_eq!(p("(x+1)y"), mul(vec![add(vec![x(), int(1)]), y()]));
    assert_eq!(
        p("(a+b)(a-b)"),
        mul(vec![
            add(vec![sym("a"), sym("b")]),
            add(vec![sym("a"), neg(sym("b"))]),
        ])
    );
}

#[test]
fn m1_factorial_then_operand() {
    assert_eq!(p("n! m"), mul(vec![fact(sym("n")), sym("m")]));
    assert_eq!(p("3!x"), mul(vec![fact(int(3)), x()]));
    assert_eq!(
        p("n!(n+1)"),
        mul(vec![fact(sym("n")), add(vec![sym("n"), int(1)])])
    );
}

#[test]
fn m1_minus_after_operand_is_subtraction() {
    assert_eq!(p("2 -x"), add(vec![int(2), neg(x())]));
    assert_eq!(p("x -1"), add(vec![x(), neg(int(1))]));
}

// ---- M2: implicit multiplication is the same operation as `*`, same precedence ----

#[test]
fn m2_products_stay_flat() {
    assert_eq!(p("x y z"), mul(vec![x(), y(), sym("z")]));
    assert_eq!(p("a*b c"), mul(vec![sym("a"), sym("b"), sym("c")]));
    assert_eq!(p("a b*c"), mul(vec![sym("a"), sym("b"), sym("c")]));
    assert_eq!(p("2x"), p("2*x"));
}

#[test]
fn m2_normal_mode_division_rows() {
    // §6 table, column `normal`
    assert_eq!(p("1/2x"), mul(vec![div(int(1), int(2)), x()])); // row 1
    assert_eq!(p("1/2 x"), mul(vec![div(int(1), int(2)), x()])); // row 2
    assert_eq!(p("x/2y"), mul(vec![div(x(), int(2)), y()])); // row 8
    assert_eq!(p("a/b c"), mul(vec![div(sym("a"), sym("b")), sym("c")])); // row 4, word mode
}

#[test]
fn m2_juxtaposition_then_division() {
    // C2 example: 2xy/3 (here word mode: 2 x y/3)
    assert_eq!(p("2 x y/3"), div(mul(vec![int(2), x(), y()]), int(3)));
    assert_eq!(
        p("a b/c d"),
        mul(vec![div(mul(vec![sym("a"), sym("b")]), sym("c")), sym("d")])
    );
}

#[test]
fn m2_products_bind_tighter_than_sums_and_relations() {
    assert_eq!(
        p("2x + 3y"),
        add(vec![mul(vec![int(2), x()]), mul(vec![int(3), y()])])
    );
    assert_eq!(p("2x = 4"), eq(mul(vec![int(2), x()]), int(4)));
}

// ---- M3: adjacent numbers multiply ----

#[test]
fn m3_adjacent_numbers() {
    assert_eq!(p("2 3"), mul(vec![int(2), int(3)]));
    assert_eq!(p("2 3 4"), mul(vec![int(2), int(3), int(4)]));
}

// ---- P3 and prefix minus: ^ and - bind tighter than implicit multiplication ----

#[test]
fn p3_power_binds_tighter() {
    assert_eq!(p("2^3x"), mul(vec![pow(int(2), int(3)), x()])); // row 6
    assert_eq!(p("x^2y"), mul(vec![pow(x(), int(2)), y()]));
    assert_eq!(p("2x^2"), mul(vec![int(2), pow(x(), int(2))]));
    assert_eq!(p("x^-2y"), mul(vec![pow(x(), neg(int(2))), y()]));
}

#[test]
fn prefix_minus_with_implicit_product() {
    assert_eq!(p("-2x^2"), mul(vec![neg(int(2)), pow(x(), int(2))])); // row 7
    assert_eq!(p("-x y"), mul(vec![neg(x()), y()]));
    assert_eq!(
        p("a - 2x"),
        add(vec![sym("a"), neg(mul(vec![int(2), x()]))])
    );
}

// ---- tokens that still cannot follow an operand ----

#[test]
fn errors_are_unchanged() {
    let e = parse("x (", &ctx()).expect_err("unclosed");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedEnd);
    let e = parse("(x+1))", &ctx()).expect_err("extra )");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 5..6);
}
