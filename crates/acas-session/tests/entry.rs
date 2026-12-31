//! Entry kinds and bodies.

use std::sync::Arc;

use acas_expr::build::*;
use acas_expr::parser::parse;
use acas_expr::{Expr, Head, Hint, ParseErrorKind};
use acas_session::{Body, Entry, EntryId, EntryKind, Provenance, Session};

fn kind_of(expr: Expr) -> EntryKind {
    let mut s = Session::new();
    let id = s.append(expr, None, Provenance::Authored);
    s.get(id).expect("entry").kind()
}

#[test]
fn an_expression_entry() {
    assert_eq!(kind_of(add(vec![sym("x"), int(1)])), EntryKind::Expression);
    assert_eq!(kind_of(sym("x")), EntryKind::Expression);
}

#[test]
fn every_top_level_relation_is_an_equation() {
    for head in [Head::Eq, Head::Ne, Head::Lt, Head::Le, Head::Gt, Head::Ge] {
        let relation = node(head.clone(), vec![sym("x"), int(1)]);
        assert_eq!(kind_of(relation), EntryKind::Equation, "{head:?}");
    }
}

#[test]
fn a_relation_inside_is_still_an_expression() {
    let inside = vector(vec![eq(sym("x"), int(1)), eq(sym("y"), int(2))]);
    assert_eq!(kind_of(inside), EntryKind::Expression);
}

#[test]
fn a_definition_entry() {
    assert_eq!(kind_of(define(sym("a"), int(3))), EntryKind::Definition);
    let f = define(call("f", vec![sym("x")]), pow(sym("x"), int(2)));
    assert_eq!(kind_of(f), EntryKind::Definition);
}

#[test]
fn an_expression_body_has_its_expr() {
    let mut s = Session::new();
    let id = s.append(sym("x"), Some("x".into()), Provenance::Authored);
    let entry = s.get(id).expect("entry");
    assert_eq!(entry.body, Body::Expr(sym("x")));
    assert_eq!(entry.expr(), Some(&sym("x")));
}

#[test]
fn a_comment_holds_text_not_an_expr() {
    let mut s = Session::new();
    let id = s.append_comment("integrate by parts next".into());
    let entry = s.get(id).expect("entry");
    assert_eq!(entry.kind(), EntryKind::Comment);
    assert_eq!(entry.body, Body::Comment("integrate by parts next".into()));
    assert_eq!(entry.expr(), None);
    assert_eq!(entry.input, None);
    assert_eq!(entry.provenance, Provenance::Authored);
}

#[test]
fn comments_and_expressions_share_ids_and_positions() {
    let mut s = Session::new();
    let a = s.append(sym("a"), None, Provenance::Authored);
    let note = s.append_comment("note".into());
    let b = s.append(sym("b"), None, Provenance::Authored);
    assert_eq!([a, note, b], [EntryId(1), EntryId(2), EntryId(3)]);
    assert_eq!(s.position_of(note), Some(2));
    assert_eq!(s.by_position(3).and_then(Entry::expr), Some(&sym("b")));
}

#[test]
fn hash_n_counts_comments_but_a_comment_has_no_value() {
    let mut s = Session::new();
    s.append(sym("a"), None, Provenance::Authored);
    s.append_comment("note".into());
    s.append(sym("b"), None, Provenance::Authored);
    let ctx = s.parse_context();
    // positions count comments, so `#3` is `b`; `#2` names the comment, which has no value
    assert_eq!(parse("#3", &ctx), Ok(sym("b")));
    let err = parse("#2", &ctx).expect_err("a comment is not an expression");
    assert_eq!(err.kind, ParseErrorKind::UnknownEntry(2));
    assert_eq!(err.hint, Some(Hint::EntryRange { first: 1, last: 3 }));
}

#[test]
fn entries_are_shared_between_copies_of_a_session() {
    // Undo snapshots rely on entries being shared, not deep-copied
    let mut s = Session::new();
    s.append(sym("x"), None, Provenance::Authored);
    let copy = s.clone();
    let first: &Arc<Entry> = &s.entries()[0];
    assert!(Arc::ptr_eq(first, &copy.entries()[0]));
}

#[test]
fn a_chained_relation_is_an_equation_entry() {
    let chain = node(
        Head::Chain(acas_expr::ChainKind::LtLt),
        vec![neg(int(3)), sym("x"), int(3)],
    );
    assert_eq!(kind_of(chain), EntryKind::Equation);
}

#[test]
fn a_condition_is_an_equation_entry() {
    let positive = |name| node(Head::Gt, vec![sym(name), int(0)]);
    for head in [Head::And, Head::Or] {
        let condition = node(head.clone(), vec![positive("x"), positive("y")]);
        assert_eq!(kind_of(condition), EntryKind::Equation, "{head:?}");
    }
}
