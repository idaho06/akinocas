//! Equation arithmetic: relations as operands, and the spans of its errors. Character mode
//! (the default).
//! Results are not simplified.

use acas_expr::build::*;
use acas_expr::parser::{Entries, ImplicitMul, ParseContext, parse};
use acas_expr::{Expr, Head, ParseErrorKind, parse_canonical, print_canonical};

mod common;
use common::{leak, parse_ok, x};

/// `2x + 3`
fn lhs3() -> Expr {
    add(vec![mul(vec![int(2), x()]), int(3)])
}

/// #3: 2x + 3 = 11 · #4: x = 3 · #5: x < 4 · #6: x ≠ 1 · #7: 3x = 6
fn entries() -> Entries {
    let mut entries = Entries::new();
    entries.insert(3, eq(lhs3(), int(11)));
    entries.insert(4, eq(x(), int(3)));
    entries.insert(5, node(Head::Lt, vec![x(), int(4)]));
    entries.insert(6, node(Head::Ne, vec![x(), int(1)]));
    entries.insert(7, eq(mul(vec![int(3), x()]), int(6)));
    entries
}

/// The entries above.
fn ctx() -> ParseContext<'static> {
    ParseContext {
        entries: leak(entries()),
        ..Default::default()
    }
}

fn p(input: &str) -> Expr {
    parse_ok(input, &ctx())
}

/// Parsing `input` fails with `kind`, underlining the operand at fault in `span`.
fn assert_err(input: &str, kind: ParseErrorKind, span: std::ops::Range<usize>) {
    assert_err_in(input, &ctx(), kind, span);
}

fn assert_err_in(
    input: &str,
    ctx: &ParseContext,
    kind: ParseErrorKind,
    span: std::ops::Range<usize>,
) {
    let e = parse(input, ctx).expect_err(input);
    assert_eq!(e.kind, kind, "{input}");
    assert_eq!(
        e.span,
        span,
        "{input}: underlined {:?}",
        &input[e.span.clone()]
    );
}

fn rel(head: Head, l: Expr, r: Expr) -> Expr {
    node(head, vec![l, r])
}

// ---- Table (#3 = 2x + 3 = 11) ----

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

// ---- Inequalities (#5 = x < 4) ----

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
    let mut more = entries();
    more.insert(8, node(Head::Le, vec![x(), int(4)]));
    let c = ParseContext {
        entries: &more,
        ..Default::default()
    };
    let e = parse("-#8", &c).expect("parses");
    assert_eq!(e, rel(Head::Ge, neg(x()), neg(int(4))));
}

#[test]
fn r3_unknown_or_zero_factor_is_an_error() {
    assert_err("k #5", ParseErrorKind::UnknownSign, 0..1);
    assert_err("#5 / k", ParseErrorKind::UnknownSign, 5..6);
    assert_err("#5 * 0", ParseErrorKind::UnknownSign, 5..6);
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
    assert_err("#5 - #5", ParseErrorKind::MixedRelations, 3..7); // < plus >: `- #5`
    assert_err("#5 + #3", ParseErrorKind::MixedRelations, 5..7); // < plus =
    assert_err("#6 + #6", ParseErrorKind::MixedRelations, 5..7); // ≠ plus ≠
}

#[test]
fn r3_inequality_power_or_function_is_an_error() {
    assert_err("#5^2", ParseErrorKind::RelationOperand, 0..2);
    assert_err("sqrt(#5)", ParseErrorKind::RelationOperand, 5..7);
    assert_err("12/#5", ParseErrorKind::RelationOperand, 3..5);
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
    assert_err("k #6", ParseErrorKind::UnknownSign, 0..1);
}

// ---- Relations anywhere else ----

#[test]
fn r4_relation_in_other_places_is_an_error() {
    assert_err("#3 * #3", ParseErrorKind::RelationOperand, 5..7);
    assert_err("max(#4, 1)", ParseErrorKind::RelationOperand, 4..6);
    assert_err("(a < b) = c", ParseErrorKind::RelationOperand, 0..7);
    assert_err("y = #4", ParseErrorKind::RelationOperand, 4..6);
    assert_err("(x = 1)!", ParseErrorKind::RelationOperand, 0..7);
}

// ---- The span is the operand at fault, wherever the error is ----

#[test]
fn e4_error_inside_a_larger_input() {
    assert_err("1 + k #5", ParseErrorKind::UnknownSign, 4..5);
    assert_err("(1 + k #5) * 2", ParseErrorKind::UnknownSign, 5..6);
    assert_err("[1, #5^2]", ParseErrorKind::RelationOperand, 4..6);
}

#[test]
fn e4_error_in_a_definition() {
    assert_err("a := k #5", ParseErrorKind::UnknownSign, 5..6);
}

#[test]
fn e4_first_factor_of_unknown_sign() {
    assert_err("2 * k * m * #5", ParseErrorKind::UnknownSign, 4..5);
}

#[test]
fn e4_first_relation_that_does_not_combine() {
    assert_err("#5 + #5 + #3", ParseErrorKind::MixedRelations, 10..12);
}

#[test]
fn e4_parenthesised_operand_includes_the_parentheses() {
    assert_err("(x < 1) * k", ParseErrorKind::UnknownSign, 10..11);
    assert_err(
        "2 + (x = 1)^2 * #4",
        ParseErrorKind::RelationOperand,
        16..18,
    );
}

#[test]
fn e4_implicit_group_in_tight_mode_is_one_operand() {
    let tight = ParseContext {
        implicit_mul: ImplicitMul::Tight,
        ..ctx()
    };
    // `2k` is one factor in tight mode, so the whole group is underlined
    assert_err_in("#5 / 2k", &tight, ParseErrorKind::UnknownSign, 5..7);
}

// ---- A relation or chain as a power exponent, and in a matrix row ----

#[test]
fn r4_relation_or_chain_in_a_power_exponent_is_an_error() {
    // Spliced into `l^exp = r^exp` it would sit inside a `Pow` operand, which prints as
    // text that does not reparse; the exponent is at fault.
    assert_err("(a = b)^(c = d)", ParseErrorKind::RelationOperand, 8..15);
    assert_err("(a = b)^(c < d)", ParseErrorKind::RelationOperand, 8..15);
    assert_err(
        "(a = b)^(c < d < e)",
        ParseErrorKind::RelationOperand,
        8..19,
    );
    // A non-relation base was already refused with a relation exponent.
    assert_err("x^(c = d)", ParseErrorKind::RelationOperand, 2..9);
}

#[test]
fn r4_power_of_an_equation_still_distributes() {
    assert_eq!(
        p("(a = b)^2"),
        eq(pow(sym("a"), int(2)), pow(sym("b"), int(2)))
    );
}

#[test]
fn r4_chain_in_a_matrix_row_is_an_error() {
    // A row may hold neither a relation nor a chain; the row is at fault.
    assert_err("[[1 < x < 2]]", ParseErrorKind::RelationOperand, 1..12);
    assert_err("[[1 < 2]]", ParseErrorKind::RelationOperand, 1..8);
    assert_eq!(
        p("[[1, 2], [3, 4]]"),
        matrix(vec![vec![int(1), int(2)], vec![int(3), int(4)]])
    );
}

// ---- Every relation input the parser accepts round-trips through canonical text ----

#[test]
fn accepted_relation_inputs_round_trip_through_canonical_text() {
    for input in [
        "a = b",
        "(a = b)^2",
        "(a = b) + 1",
        "2 * (x = 3)",
        "12/(x = 3)",
        "-(a < b)",
        "a < b",
        "1 < x < 2",
        "[x = 1, y = 2]",
        "[1 < x < 2]",
        "solve(x = 1, x)",
        "piecewise(1, x < 0, 0)",
        "[[1, 2], [3, 4]]",
        "e2 := x = 3",
    ] {
        let e = p(input);
        let text = print_canonical(&e);
        assert_eq!(parse_canonical(&text), Ok(e), "{input} -> {text}");
    }
}
