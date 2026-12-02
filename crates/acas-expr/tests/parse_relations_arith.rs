//! Equation arithmetic: relations as operands (input-syntax.md R2–R4, R2 table; ADR 0018;
//! implementation-plan P1.7b). Character mode (the default). Results are not simplified.

use acas_expr::build::*;
use acas_expr::parser::{Entries, ParseContext, parse};
use acas_expr::{Expr, Head, ParseErrorKind, is_normal_form};

fn x() -> Expr {
    sym("x")
}

/// `2x + 3`
fn lhs3() -> Expr {
    add(vec![mul(vec![int(2), x()]), int(3)])
}

/// #3: 2x + 3 = 11 · #4: x = 3 · #5: x < 4 · #6: x ≠ 1 · #7: 3x = 6
fn ctx() -> ParseContext {
    let mut entries = Entries::new();
    entries.insert(3, eq(lhs3(), int(11)));
    entries.insert(4, eq(x(), int(3)));
    entries.insert(5, node(Head::Lt, vec![x(), int(4)]));
    entries.insert(6, node(Head::Ne, vec![x(), int(1)]));
    entries.insert(7, eq(mul(vec![int(3), x()]), int(6)));
    ParseContext {
        entries,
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

fn assert_err(input: &str, kind: ParseErrorKind) {
    let e = parse(input, &ctx()).expect_err(input);
    assert_eq!(e.kind, kind, "{input}");
    assert_eq!(e.span, 0..input.len(), "{input}");
}

fn rel(head: Head, l: Expr, r: Expr) -> Expr {
    node(head, vec![l, r])
}

// ---- R2 table (#3 = 2x + 3 = 11) ----

#[test]
fn r2_row1_subtract() {
    assert_eq!(
        p("#3 - 3"),
        eq(
            add(vec![mul(vec![int(2), x()]), int(3), neg(int(3))]),
            add(vec![int(11), neg(int(3))])
        )
    );
}

#[test]
fn r2_row2_divide() {
    assert_eq!(p("#3 / 2"), eq(div(lhs3(), int(2)), div(int(11), int(2))));
}

#[test]
fn r2_row3_function() {
    assert_eq!(
        p("ln(#3)"),
        eq(func("ln", vec![lhs3()]), func("ln", vec![int(11)]))
    );
}

#[test]
fn r2_row4_add_two_equations() {
    assert_eq!(
        p("#3 + (y = 1)"),
        eq(
            add(vec![mul(vec![int(2), x()]), int(3), sym("y")]),
            add(vec![int(11), int(1)])
        )
    );
}

#[test]
fn r2_row5_multiply() {
    assert_eq!(
        p("2 * #3"),
        eq(mul(vec![int(2), lhs3()]), mul(vec![int(2), int(11)]))
    );
}

// ---- more equation arithmetic ----

#[test]
fn r2_order_of_terms_is_kept() {
    assert_eq!(
        p("3 + #3"),
        eq(
            add(vec![int(3), mul(vec![int(2), x()]), int(3)]),
            add(vec![int(3), int(11)])
        )
    );
}

#[test]
fn r2_products_stay_flat() {
    // #7: 3x = 6
    assert_eq!(
        p("2#7"),
        eq(mul(vec![int(2), int(3), x()]), mul(vec![int(2), int(6)]))
    );
}

#[test]
fn r2_negation_and_subtraction_from() {
    assert_eq!(p("-#4"), eq(neg(x()), neg(int(3))));
    assert_eq!(
        p("5 - #4"),
        eq(add(vec![int(5), neg(x())]), add(vec![int(5), neg(int(3))]))
    );
}

#[test]
fn r2_power_and_expression_over_equation() {
    assert_eq!(p("#4^2"), eq(pow(x(), int(2)), pow(int(3), int(2))));
    assert_eq!(p("12/#4"), eq(div(int(12), x()), div(int(12), int(3))));
}

#[test]
fn r2_parenthesised_relation() {
    assert_eq!(
        p("(x = 2) + 1"),
        eq(add(vec![x(), int(1)]), add(vec![int(2), int(1)]))
    );
}

#[test]
fn r2_in_a_definition() {
    assert_eq!(
        p("e2 := #4 + 1"),
        define(
            sym("e2"),
            eq(add(vec![x(), int(1)]), add(vec![int(3), int(1)]))
        )
    );
}

#[test]
fn plain_relations_are_unchanged() {
    assert_eq!(p("x + 1 = 2"), eq(add(vec![x(), int(1)]), int(2)));
    assert_eq!(p("#3"), eq(lhs3(), int(11)));
}

// ---- R3: inequalities (#5 = x < 4) ----

#[test]
fn r3_plus_and_minus_keep_the_direction() {
    assert_eq!(
        p("#5 + 1"),
        rel(Head::Lt, add(vec![x(), int(1)]), add(vec![int(4), int(1)]))
    );
    assert_eq!(
        p("#5 - y"),
        rel(
            Head::Lt,
            add(vec![x(), neg(sym("y"))]),
            add(vec![int(4), neg(sym("y"))])
        )
    );
}

#[test]
fn r3_positive_number_keeps_the_direction() {
    assert_eq!(
        p("#5 * 2"),
        rel(Head::Lt, mul(vec![x(), int(2)]), mul(vec![int(4), int(2)]))
    );
    assert_eq!(
        p("#5 / 2"),
        rel(Head::Lt, div(x(), int(2)), div(int(4), int(2)))
    );
    assert_eq!(
        p("#5 * (1/2)"),
        rel(
            Head::Lt,
            mul(vec![x(), div(int(1), int(2))]),
            mul(vec![int(4), div(int(1), int(2))])
        )
    );
}

#[test]
fn r3_negative_number_flips_the_direction() {
    assert_eq!(
        p("#5 * -2"),
        rel(
            Head::Gt,
            mul(vec![x(), neg(int(2))]),
            mul(vec![int(4), neg(int(2))])
        )
    );
    assert_eq!(
        p("#5 / -2"),
        rel(Head::Gt, div(x(), neg(int(2))), div(int(4), neg(int(2))))
    );
    assert_eq!(p("-#5"), rel(Head::Gt, neg(x()), neg(int(4))));
}

#[test]
fn r3_other_inequalities_flip_too() {
    let mut c = ctx();
    c.entries.insert(8, node(Head::Le, vec![x(), int(4)]));
    let e = parse("-#8", &c).expect("parses");
    assert_eq!(e, rel(Head::Ge, neg(x()), neg(int(4))));
}

#[test]
fn r3_unknown_or_zero_factor_is_an_error() {
    assert_err("k #5", ParseErrorKind::UnknownSign);
    assert_err("#5 / k", ParseErrorKind::UnknownSign);
    assert_err("#5 * 0", ParseErrorKind::UnknownSign);
}

#[test]
fn r3_same_kind_inequalities_add() {
    assert_eq!(
        p("#5 + #5"),
        rel(Head::Lt, add(vec![x(), x()]), add(vec![int(4), int(4)]))
    );
}

#[test]
fn r3_different_relations_do_not_combine() {
    assert_err("#5 - #5", ParseErrorKind::MixedRelations); // < plus >
    assert_err("#5 + #3", ParseErrorKind::MixedRelations); // < plus =
    assert_err("#6 + #6", ParseErrorKind::MixedRelations); // ≠ plus ≠
}

#[test]
fn r3_inequality_power_or_function_is_an_error() {
    assert_err("#5^2", ParseErrorKind::RelationOperand);
    assert_err("sqrt(#5)", ParseErrorKind::RelationOperand);
    assert_err("12/#5", ParseErrorKind::RelationOperand);
}

#[test]
fn r3_not_equal() {
    assert_eq!(
        p("#6 + 1"),
        rel(Head::Ne, add(vec![x(), int(1)]), add(vec![int(1), int(1)]))
    );
    assert_eq!(
        p("#6 * -2"),
        rel(
            Head::Ne,
            mul(vec![x(), neg(int(2))]),
            mul(vec![int(1), neg(int(2))])
        )
    );
    assert_err("k #6", ParseErrorKind::UnknownSign);
}

// ---- R4: relations anywhere else ----

#[test]
fn r4_relation_in_other_places_is_an_error() {
    assert_err("#3 * #3", ParseErrorKind::RelationOperand);
    assert_err("max(#4, 1)", ParseErrorKind::RelationOperand);
    assert_err("[#4, 1]", ParseErrorKind::RelationOperand);
    assert_err("(a < b) = c", ParseErrorKind::RelationOperand);
    assert_err("y = #4", ParseErrorKind::RelationOperand);
    assert_err("(x = 1)!", ParseErrorKind::RelationOperand);
}
