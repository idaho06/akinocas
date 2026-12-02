//! Definitions with `:=` (input-syntax.md S3, N7, §6 level 1; implementation-plan P1.7).
//! Character mode (the default) unless a test says otherwise.

use acas_expr::build::*;
use acas_expr::names::{UserName, UserNames};
use acas_expr::parser::{InputMode, ParseContext, parse};
use acas_expr::{Expr, ParseError, ParseErrorKind, is_normal_form};

fn parse_ok(input: &str, ctx: &ParseContext) -> Expr {
    let e = parse(input, ctx).unwrap_or_else(|err| panic!("parse({input:?}) failed: {err}"));
    assert!(
        is_normal_form(&e),
        "parse({input:?}) not in normal form: {e:?}"
    );
    e
}

/// Character mode, no user names.
fn c(input: &str) -> Expr {
    parse_ok(input, &ParseContext::default())
}

fn err(input: &str) -> ParseError {
    match parse(input, &ParseContext::default()) {
        Ok(e) => panic!("parse({input:?}) should fail, got {e:?}"),
        Err(e) => e,
    }
}

fn assert_err(input: &str, kind: ParseErrorKind, span: std::ops::Range<usize>) {
    let e = err(input);
    assert_eq!(e.kind, kind, "{input}");
    assert_eq!(e.span, span, "{input}");
}

fn x() -> Expr {
    sym("x")
}
fn y() -> Expr {
    sym("y")
}

// ---- S3: variable and function definitions ----

#[test]
fn s3_variable_definition() {
    assert_eq!(c("a := 3"), define(sym("a"), int(3)));
    assert_eq!(c("a:=3"), define(sym("a"), int(3)));
    assert_eq!(c("c := 2xy"), define(sym("c"), mul(vec![int(2), x(), y()])));
}

#[test]
fn s3_function_definition() {
    assert_eq!(
        c("f(x) := x^2"),
        define(call("f", vec![x()]), pow(x(), int(2)))
    );
    assert_eq!(
        c("g(x, y) := x y"),
        define(call("g", vec![x(), y()]), mul(vec![x(), y()]))
    );
}

#[test]
fn s3_right_side_may_be_a_relation() {
    assert_eq!(
        c("eq := x^2 = 4"),
        define(sym("eq"), eq(pow(x(), int(2)), int(4)))
    );
}

#[test]
fn s3_word_mode() {
    let ctx = ParseContext {
        input_mode: InputMode::Word,
        ..Default::default()
    };
    assert_eq!(parse_ok("ab := 2", &ctx), define(sym("ab"), int(2)));
    assert_eq!(
        parse_ok("f(x) := x y", &ctx),
        define(call("f", vec![x()]), mul(vec![x(), y()]))
    );
}

// ---- N7: the left side is read in word mode ----

#[test]
fn n7_multi_letter_names_on_the_left() {
    assert_eq!(c("ab := 2"), define(sym("ab"), int(2)));
    assert_eq!(c("x2 := 5"), define(sym("x2"), int(5)));
    assert_eq!(
        c("area(r) := pi r^2"),
        define(
            call("area", vec![sym("r")]),
            mul(vec![sym("pi"), pow(sym("r"), int(2))])
        )
    );
}

#[test]
fn n6a_greek_letter_on_the_left() {
    assert_eq!(c("α := 1"), define(sym("alpha"), int(1)));
}

#[test]
fn right_side_uses_session_names() {
    let mut user = UserNames::new();
    user.define("ab", UserName::Variable);
    let ctx = ParseContext {
        user_names: user,
        ..Default::default()
    };
    assert_eq!(
        parse_ok("c := abc", &ctx),
        define(sym("c"), mul(vec![sym("ab"), sym("c")]))
    );
}

// ---- Proposed: parameters and the defined name are known on the right ----

#[test]
fn parameters_are_known_names_on_the_right() {
    assert_eq!(
        c("f(rate) := 2rate"),
        define(call("f", vec![sym("rate")]), mul(vec![int(2), sym("rate")]))
    );
}

#[test]
fn the_defined_function_is_known_on_the_right() {
    assert_eq!(
        c("f(x) := f(x-1)"),
        define(
            call("f", vec![x()]),
            call("f", vec![add(vec![x(), neg(int(1))])])
        )
    );
}

#[test]
fn the_defined_variable_is_known_on_the_right() {
    assert_eq!(
        c("ab := ab + 1"),
        define(sym("ab"), add(vec![sym("ab"), int(1)]))
    );
}

// ---- errors ----

#[test]
fn define_must_be_at_top_level() {
    assert_err("(a := 3)", ParseErrorKind::DefineNotTopLevel, 3..5);
    assert_err("1 + (a := 2)", ParseErrorKind::DefineNotTopLevel, 7..9);
    assert_err("a := b := c", ParseErrorKind::DefineNotTopLevel, 7..9);
}

#[test]
fn left_side_must_be_a_name_or_a_call() {
    assert_err("a + 1 := 3", ParseErrorKind::BadDefinitionTarget, 0..5);
    assert_err("2 := 3", ParseErrorKind::BadDefinitionTarget, 0..1);
    assert_err("f(2) := 1", ParseErrorKind::BadDefinitionTarget, 0..4);
    assert_err("f(x+1) := 1", ParseErrorKind::BadDefinitionTarget, 0..6);
    assert_err("f() := 1", ParseErrorKind::BadDefinitionTarget, 0..3);
    assert_err(":= 3", ParseErrorKind::BadDefinitionTarget, 0..2);
}

#[test]
fn parameters_must_be_distinct() {
    assert_err("f(x, x) := 1", ParseErrorKind::DuplicateParameter, 5..6);
}

#[test]
fn reserved_names_cannot_be_defined() {
    assert_err("sin := 3", ParseErrorKind::ReservedName, 0..3);
    assert_err("sin(x) := x", ParseErrorKind::ReservedName, 0..3);
    assert_err("pi := 3", ParseErrorKind::ReservedName, 0..2);
    assert_err("e := 2", ParseErrorKind::ReservedName, 0..1);
    assert_err("inf := 1", ParseErrorKind::ReservedName, 0..3);
    assert_err("f(pi) := 1", ParseErrorKind::ReservedName, 2..4);
}

#[test]
fn missing_right_side() {
    assert_err("a :=", ParseErrorKind::UnexpectedEnd, 4..4);
}
