//! Entry references `#n` (input-syntax.md S4, L5, M1; implementation-plan P1.7).
//! Character mode (the default). Relations as operands (`#3 - 3` on an equation) are P1.7b.

use acas_expr::build::*;
use acas_expr::parser::{Entries, ParseContext, parse};
use acas_expr::{Expr, ParseErrorKind, is_normal_form};

/// Entry 1 = `a + b`, entry 2 = `3x`, entry 3 = `x^2`.
fn ctx() -> ParseContext {
    let mut entries = Entries::new();
    entries.insert(1, add(vec![sym("a"), sym("b")]));
    entries.insert(2, mul(vec![int(3), sym("x")]));
    entries.insert(3, pow(sym("x"), int(2)));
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

fn a_plus_b() -> Expr {
    add(vec![sym("a"), sym("b")])
}

#[test]
fn s4_reference_is_replaced_by_a_copy() {
    assert_eq!(p("#1"), a_plus_b());
    assert_eq!(p("#3"), pow(sym("x"), int(2)));
}

#[test]
fn s4_reference_behaves_like_a_parenthesised_expression() {
    // flat sums and products are kept (normal form)
    assert_eq!(p("#1 + c"), add(vec![sym("a"), sym("b"), sym("c")]));
    assert_eq!(p("2*#2"), mul(vec![int(2), int(3), sym("x")]));
    assert_eq!(p("#1^2"), pow(a_plus_b(), int(2)));
    assert_eq!(p("-#1"), neg(a_plus_b()));
    assert_eq!(p("#1 - #1"), add(vec![sym("a"), sym("b"), neg(a_plus_b())]));
}

#[test]
fn m1_reference_starts_an_implicit_factor() {
    assert_eq!(p("2#1"), mul(vec![int(2), a_plus_b()]));
    assert_eq!(p("x#1"), mul(vec![sym("x"), a_plus_b()]));
    assert_eq!(p("#1#3"), mul(vec![a_plus_b(), pow(sym("x"), int(2))]));
}

#[test]
fn reference_as_a_function_argument() {
    assert_eq!(p("sqrt(#3)"), func("sqrt", vec![pow(sym("x"), int(2))]));
    assert_eq!(
        p("[#1, #2]"),
        vector(vec![a_plus_b(), mul(vec![int(3), sym("x")])])
    );
}

#[test]
fn reference_in_a_definition() {
    assert_eq!(p("y := #1"), define(sym("y"), a_plus_b()));
}

#[test]
fn s4_missing_entry_is_an_error() {
    let e = parse("x + #9", &ctx()).expect_err("no entry 9");
    assert_eq!(e.kind, ParseErrorKind::UnknownEntry(9));
    assert_eq!(e.span, 4..6);
    let e = parse("#0", &ctx()).expect_err("entries start at 1");
    assert_eq!(e.kind, ParseErrorKind::UnknownEntry(0));
}

#[test]
fn no_entries_by_default() {
    let e = parse("#1", &ParseContext::default()).expect_err("no entries");
    assert_eq!(e.kind, ParseErrorKind::UnknownEntry(1));
}
