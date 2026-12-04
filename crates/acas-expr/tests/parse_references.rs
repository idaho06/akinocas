//! Entry references `#n` (input-syntax.md S4, L5, M1; implementation-plan P1.7).
//! Character mode (the default). Relations as operands (`#3 - 3` on an equation) are P1.7b.

use acas_expr::build::*;
use acas_expr::parser::{Entries, EntryLookup, ParseContext, parse};
use acas_expr::{Expr, Hint, ParseErrorKind};

mod common;
use common::{leak, parse_ok};

/// Entry 1 = `a + b`, entry 2 = `3x`, entry 3 = `x^2`.
fn ctx() -> ParseContext<'static> {
    let mut entries = Entries::new();
    entries.insert(1, add(vec![sym("a"), sym("b")]));
    entries.insert(2, mul(vec![int(3), sym("x")]));
    entries.insert(3, pow(sym("x"), int(2)));
    ParseContext {
        entries: leak(entries),
        ..Default::default()
    }
}

fn p(input: &str) -> Expr {
    parse_ok(input, &ctx())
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

/// A session-like lookup (P3.4): entries by position, where some positions hold no value (a
/// comment in the session).
#[derive(Debug)]
struct Rows(Vec<Option<Expr>>);

impl EntryLookup for Rows {
    fn entry(&self, n: usize) -> Option<&Expr> {
        self.0.get(n.checked_sub(1)?)?.as_ref()
    }

    fn entry_range(&self) -> Option<(usize, usize)> {
        let first = self.0.iter().position(Option::is_some)? + 1;
        let last = self.0.iter().rposition(Option::is_some)? + 1;
        Some((first, last))
    }
}

#[test]
fn any_entry_lookup_can_be_borrowed() {
    let rows = Rows(vec![None, Some(sym("a")), None, Some(sym("b")), None]);
    let ctx = ParseContext {
        entries: &rows,
        ..Default::default()
    };
    assert_eq!(parse_ok("#2 + #4", &ctx), add(vec![sym("a"), sym("b")]));
    let e = parse("#3", &ctx).expect_err("no value at #3");
    assert_eq!(e.kind, ParseErrorKind::UnknownEntry(3));
    assert_eq!(e.hint, Some(Hint::EntryRange { first: 2, last: 4 }));
}

#[test]
fn entries_report_their_range() {
    let mut entries = Entries::new();
    assert_eq!(entries.entry_range(), None);
    entries.insert(2, sym("a"));
    entries.insert(5, sym("b"));
    assert_eq!(entries.entry_range(), Some((2, 5)));
    assert_eq!(EntryLookup::entry(&entries, 5), Some(&sym("b")));
}
