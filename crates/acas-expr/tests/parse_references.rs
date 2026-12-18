//! Entry references `#n`. Character mode (the default); relations as operands (`#3 - 3` on
//! an equation) are tested here too.

use acas_expr::build::*;
use acas_expr::parser::{Entries, EntryLookup, MAX_NODES, ParseContext, parse};
use acas_expr::{Expr, Head, Hint, ParseErrorKind};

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

/// A session-like lookup: entries by position, where some positions hold no value (a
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

// ---- The node budget of a parse ----
// A `#n` copies the entry's whole tree, so chained references double each time; the parse
// counts every node it builds (copies included) and refuses past MAX_NODES.

#[test]
fn the_node_budget_is_100_000() {
    assert_eq!(MAX_NODES, 100_000);
}

#[test]
fn a_doubling_reference_chain_is_refused() {
    // e1 = x and e_k = "#(k-1) #(k-1)": the tree of e_k has 2^k - 1 nodes, so the chain
    // reaches e16 within the budget and the next doubling is ExpressionTooLarge on the `#n`
    // that crosses it.
    let mut entries = Entries::new();
    entries.insert(1, sym("x"));
    let mut last = 1;
    for k in 2..40 {
        let ctx = ParseContext {
            entries: &entries,
            ..Default::default()
        };
        let input = format!("#{} #{}", k - 1, k - 1);
        match parse(&input, &ctx) {
            Ok(expr) => {
                entries.insert(k, expr);
                last = k;
            }
            Err(e) => {
                assert_eq!(e.kind, ParseErrorKind::ExpressionTooLarge, "{input}");
                let hash = input.rfind('#').expect("two references");
                assert_eq!(e.span, hash..input.len(), "{input}");
                assert!(last >= 16, "the chain stopped too early at e{last}");
                return;
            }
        }
    }
    panic!("the doubling chain never crossed the node budget");
}

#[test]
fn one_reference_to_a_large_entry_fits_the_budget() {
    // an entry of 50_001 nodes: one reference fits, two references do not
    let big = node(Head::Vector, (0..50_000).map(|_| int(1)).collect());
    let mut entries = Entries::new();
    entries.insert(1, big);
    let ctx = ParseContext {
        entries: leak(entries),
        ..Default::default()
    };
    assert!(parse("#1", &ctx).is_ok());
    assert!(parse("#1 + #1", &ctx).is_err());
    let e = parse("#1 #1", &ctx).expect_err("past the budget");
    assert_eq!(e.kind, ParseErrorKind::ExpressionTooLarge);
    assert_eq!(e.span, 3..5);
}

#[test]
fn a_huge_flat_input_is_refused_too() {
    // MAX_NODES + 1 terms of `1`: the leaves alone cross the budget mid-sum; the term at
    // index k (0-based) sits at byte 2k
    let input = vec!["1"; MAX_NODES + 1].join("+");
    let e = parse(&input, &ParseContext::default()).expect_err("past the budget");
    assert_eq!(e.kind, ParseErrorKind::ExpressionTooLarge);
    assert_eq!(e.span, 2 * MAX_NODES..2 * MAX_NODES + 1);
}
