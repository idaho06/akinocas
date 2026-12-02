//! Vectors and matrices (input-syntax.md S1, M1; implementation-plan P1.7).
//! Character mode (the default).

use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, ParseError, ParseErrorKind, is_normal_form};

fn c(input: &str) -> Expr {
    let e = parse(input, &ParseContext::default())
        .unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"));
    assert!(
        is_normal_form(&e),
        "parse({input:?}) not in normal form: {e:?}"
    );
    e
}

fn err(input: &str) -> ParseError {
    match parse(input, &ParseContext::default()) {
        Ok(e) => panic!("parse({input:?}) should fail, got {e:?}"),
        Err(e) => e,
    }
}

fn x() -> Expr {
    sym("x")
}
fn y() -> Expr {
    sym("y")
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

#[test]
fn s1_ragged_rows_are_an_error() {
    let e = err("[[1, 2], [3]]");
    assert_eq!(e.kind, ParseErrorKind::BadMatrix);
    assert_eq!(e.span, 0..13);
}

#[test]
fn s1_rows_mixed_with_items_are_an_error() {
    let e = err("[[1, 2], 3]");
    assert_eq!(e.kind, ParseErrorKind::BadMatrix);
    assert_eq!(e.span, 0..11);
    assert_eq!(err("[1, [2, 3]]").kind, ParseErrorKind::BadMatrix);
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
fn empty_vector_is_an_error() {
    let e = err("[]");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 1..2);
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
