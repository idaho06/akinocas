//! Trailing `=` on the author line: `expr =`. Character mode (the default).

use acas_expr::build::*;
use acas_expr::parser::{Entries, Input, ParseContext, parse, parse_input};
use acas_expr::{ParseError, ParseErrorKind, is_normal_form};

mod common;
use common::leak;

/// #1: a + b · #4: x = 3
fn ctx() -> ParseContext<'static> {
    let mut entries = Entries::new();
    entries.insert(1, add(vec![sym("a"), sym("b")]));
    entries.insert(4, eq(sym("x"), int(3)));
    ParseContext {
        entries: leak(entries),
        ..Default::default()
    }
}

fn input(s: &str) -> Input {
    let i = parse_input(s, &ctx()).unwrap_or_else(|err| panic!("parse_input({s:?}) failed: {err}"));
    let (Input::Expr(e) | Input::Guess(e)) = &i;
    assert!(
        is_normal_form(e),
        "parse_input({s:?}) not in normal form: {e:?}"
    );
    i
}

fn input_err(s: &str) -> ParseError {
    match parse_input(s, &ctx()) {
        Ok(i) => panic!("parse_input({s:?}) should fail, got {i:?}"),
        Err(e) => e,
    }
}

// ---- Trailing `=` ----

#[test]
fn r1_trailing_equals_is_a_guess() {
    assert_eq!(input("38*42 ="), Input::Guess(mul(vec![int(38), int(42)])));
    assert_eq!(input("38*42="), Input::Guess(mul(vec![int(38), int(42)])));
    assert_eq!(
        input("2xy =  "),
        Input::Guess(mul(vec![int(2), sym("x"), sym("y")]))
    );
    assert_eq!(input("#1 ="), Input::Guess(add(vec![sym("a"), sym("b")])));
    assert_eq!(
        input("sin(x)^2 ="),
        Input::Guess(pow(func("sin", vec![sym("x")]), int(2)))
    );
}

#[test]
fn r1_other_inputs_are_ordinary() {
    assert_eq!(input("x + 1"), Input::Expr(add(vec![sym("x"), int(1)])));
    assert_eq!(input("x = 2"), Input::Expr(eq(sym("x"), int(2))));
    assert_eq!(input("a := 3"), Input::Expr(define(sym("a"), int(3))));
    assert_eq!(
        input("#4 + 1"),
        Input::Expr(eq(add(vec![sym("x"), int(1)]), add(vec![int(3), int(1)])))
    );
}

#[test]
fn r1_parse_input_agrees_with_parse() {
    for s in ["x + 1", "x = 2", "x < 4", "a := 3", "[1, 2]", "#4 - 3"] {
        assert_eq!(
            parse_input(s, &ctx()),
            parse(s, &ctx()).map(Input::Expr),
            "{s}"
        );
    }
}

#[test]
fn r1_plain_parse_rejects_a_trailing_equals() {
    let e = parse("x =", &ctx()).expect_err("parse has no guesses");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedEnd);
    assert_eq!(e.span, 3..3);
}

// ---- errors ----

#[test]
fn r1_guess_of_a_relation_is_an_error() {
    let e = input_err("x = 1 =");
    assert_eq!(e.kind, ParseErrorKind::ChainedRelation);
    assert_eq!(e.span, 6..7);
    let e = input_err("x < 1 =");
    assert_eq!(e.kind, ParseErrorKind::ChainedRelation);
    assert_eq!(e.span, 6..7);
    // a relation from an entry or from equation arithmetic counts too
    let e = input_err("#4 - 3 =");
    assert_eq!(e.kind, ParseErrorKind::ChainedRelation);
    assert_eq!(e.span, 7..8);
}

#[test]
fn r1_guess_of_a_chained_relation_is_an_error() {
    // `1 < x < 5` is a chain, not a relation: a trailing `=` after it is ChainedRelation
    // on that `=`, exactly as `parse` reports on the whole input.
    let e = input_err("1 < x < 5 =");
    assert_eq!(e.kind, ParseErrorKind::ChainedRelation);
    assert_eq!(e.span, 10..11);
    assert_eq!(
        parse("1 < x < 5 =", &ctx())
            .expect_err("parse rejects it too")
            .kind,
        ParseErrorKind::ChainedRelation
    );
    // without the trailing `=` the chain is an ordinary input
    assert!(matches!(input("1 < x < 5"), Input::Expr(_)));
    // `x = 3 =` keeps its behaviour: ChainedRelation on the trailing `=`
    let e = input_err("x = 3 =");
    assert_eq!(e.kind, ParseErrorKind::ChainedRelation);
    assert_eq!(e.span, 6..7);
}

#[test]
fn r1_guess_of_a_definition_is_an_error() {
    let e = input_err("a := 3 =");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedEnd);
    assert_eq!(e.span, 8..8);
}

#[test]
fn r1_nothing_before_the_equals_is_an_error() {
    let e = input_err("=");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 0..1);
    let e = input_err("x + =");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 4..5);
}

#[test]
fn r1_only_one_trailing_equals() {
    let e = input_err("x = =");
    assert_eq!(e.kind, ParseErrorKind::UnexpectedToken);
    assert_eq!(e.span, 4..5);
}
