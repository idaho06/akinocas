//! Vectors and matrices.
//! Character mode (the default).

use acas_expr::build::*;
use acas_expr::parser::ParseContext;
use acas_expr::{Expr, ParseError, ParseErrorKind, parse_canonical, print_canonical};

mod common;
use common::{parse_err, parse_ok, x, y};

fn c(input: &str) -> Expr {
    parse_ok(input, &ParseContext::default())
}

fn err(input: &str) -> ParseError {
    parse_err(input, &ParseContext::default())
}

// ---- vectors ----

#[test]
fn s1_vectors() {
    assert_eq!(c("[1, 2, 3]"), vector(vec![int(1), int(2), int(3)]));
    assert_eq!(c("[x]"), vector(vec![x()]));
    assert_eq!(c("[1,2]"), vector(vec![int(1), int(2)]));
}

#[test]
fn s1_vector_items_are_expressions() {
    assert_eq!(
        c("[x+1, 2xy, sin x]"),
        vector(vec![
            add(vec![x(), int(1)]),
            mul(vec![int(2), x(), y()]),
            func("sin", vec![x()]),
        ])
    );
}

// ---- matrices ----

#[test]
fn s1_matrices_are_given_by_rows() {
    assert_eq!(
        c("[[1, 2], [3, 4]]"),
        matrix(vec![vec![int(1), int(2)], vec![int(3), int(4)]])
    );
    assert_eq!(c("[[1, 2]]"), matrix(vec![vec![int(1), int(2)]]));
    assert_eq!(c("[[x], [y]]"), matrix(vec![vec![x()], vec![y()]]));
}

/// Checks that `input` is the plain list `expected` and that its canonical text reads back.
fn assert_list(input: &str, expected: Vec<Expr>) {
    let list = c(input);
    assert_eq!(list, vector(expected), "{input}");
    let text = print_canonical(&list);
    assert_eq!(
        parse_canonical(&text),
        Ok(list),
        "{input} printed as {text}"
    );
}

#[test]
fn s1_ragged_rows_are_a_list() {
    let pair = vector(vec![int(1), int(2)]);
    assert_list("[[1, 2], [3]]", vec![pair.clone(), vector(vec![int(3)])]);
    assert_list("[[], [1]]", vec![vector(vec![]), vector(vec![int(1)])]);
}

#[test]
fn s1_rows_mixed_with_items_are_a_list() {
    let pair = vector(vec![int(1), int(2)]);
    assert_list("[[1, 2], 3]", vec![pair.clone(), int(3)]);
    assert_list("[1, [1, 2]]", vec![int(1), pair]);
}

#[test]
fn s1_rows_holding_relations_are_a_list() {
    let row = |items: &[&str]| vector(items.iter().map(|item| c(item)).collect());
    assert_list("[[x = 1], [x = 2]]", vec![row(&["x = 1"]), row(&["x = 2"])]);
    assert_list(
        "[[1, x = 1], [2, 3]]",
        vec![row(&["1", "x = 1"]), row(&["2", "3"])],
    );
}

// ---- brackets as operands (M1) ----

#[test]
fn m1_bracket_starts_an_implicit_factor() {
    assert_eq!(
        c("2[1, 2]"),
        mul(vec![int(2), vector(vec![int(1), int(2)])])
    );
}

#[test]
fn m1_bracket_ends_an_operand() {
    assert_eq!(c("[1, 2]x"), mul(vec![vector(vec![int(1), int(2)]), x()]));
    assert_eq!(
        c("[1, 2][3, 4]"),
        mul(vec![
            vector(vec![int(1), int(2)]),
            vector(vec![int(3), int(4)]),
        ])
    );
}

#[test]
fn vectors_with_operators() {
    assert_eq!(c("[1, 2]^2"), pow(vector(vec![int(1), int(2)]), int(2)));
    assert_eq!(
        c("[x, y] = [1, 2]"),
        eq(vector(vec![x(), y()]), vector(vec![int(1), int(2)]))
    );
    assert_eq!(
        c("v := [1, 2]"),
        define(sym("v"), vector(vec![int(1), int(2)]))
    );
}

// ---- syntax errors ----

#[test]
fn the_empty_list_is_a_vector_with_no_items() {
    assert_eq!(c("[]"), vector(vec![]));
    assert_eq!(c("[ ]"), vector(vec![]));
}

#[test]
fn trailing_comma_is_an_error() {
    let e = err("[1, ]");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 4..5);
}

#[test]
fn unclosed_bracket_is_an_error() {
    let e = err("[1, 2");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedEnd);
    assert_eq!(e.span, 5..5);
    assert_eq!(err("[1, 2)").kind, ParseErrorKind::UnexpectedToken);
}
