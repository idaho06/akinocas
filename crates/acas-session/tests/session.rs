//! Minimal session (implementation-plan P2.1; document-model.md §1; ADR 0021 §4).

use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Path};
use std::collections::BTreeMap;

use acas_session::{EntryId, Provenance, Session, SessionSettings};

fn typed(session: &mut Session, expr: Expr) -> EntryId {
    session.append(expr, None, Provenance::Authored)
}

/// `#1 = a`, `#2 = b`, `#3 = c`.
fn abc() -> (Session, [EntryId; 3]) {
    let mut s = Session::new();
    let ids = [
        typed(&mut s, sym("a")),
        typed(&mut s, sym("b")),
        typed(&mut s, sym("c")),
    ];
    (s, ids)
}

#[test]
fn new_session_is_empty() {
    let s = Session::new();
    assert!(s.entries().is_empty());
    assert_eq!(s.by_position(1), None);
    assert_eq!(s.parse_entries(), Default::default());
}

#[test]
fn ids_start_at_one_and_increase() {
    let (_, ids) = abc();
    assert_eq!(ids, [EntryId(1), EntryId(2), EntryId(3)]);
}

#[test]
fn append_keeps_order_and_contents() {
    let mut s = Session::new();
    let id = s.append(sym("x"), Some("x".into()), Provenance::Authored);
    let entry = &s.entries()[0];
    assert_eq!(entry.id, id);
    assert_eq!(entry.expr(), Some(&sym("x")));
    assert_eq!(entry.input.as_deref(), Some("x"));
    assert_eq!(entry.provenance, Provenance::Authored);
}

#[test]
fn entries_are_in_display_order() {
    let (s, _) = abc();
    let exprs: Vec<_> = s
        .entries()
        .iter()
        .filter_map(|e| e.expr().cloned())
        .collect();
    assert_eq!(exprs, vec![sym("a"), sym("b"), sym("c")]);
}

#[test]
fn get_by_id() {
    let (s, ids) = abc();
    assert_eq!(s.get(ids[1]).and_then(|e| e.expr()), Some(&sym("b")));
    assert_eq!(s.get(EntryId(99)), None);
    assert_eq!(s.get(EntryId(0)), None);
}

#[test]
fn by_position_is_one_based() {
    let (s, _) = abc();
    assert_eq!(s.by_position(1).and_then(|e| e.expr()), Some(&sym("a")));
    assert_eq!(s.by_position(3).and_then(|e| e.expr()), Some(&sym("c")));
    assert_eq!(s.by_position(0), None);
    assert_eq!(s.by_position(4), None);
}

#[test]
fn position_of_id() {
    let (s, ids) = abc();
    assert_eq!(s.position_of(ids[0]), Some(1));
    assert_eq!(s.position_of(ids[2]), Some(3));
    assert_eq!(s.position_of(EntryId(42)), None);
}

#[test]
fn command_provenance_is_kept() {
    let (mut s, ids) = abc();
    let prov = Provenance::Command {
        command: "algebra.simplify".into(),
        inputs: vec![ids[0]],
        selection: Some(Path(vec![1])),
        args: BTreeMap::new(),
        settings: SessionSettings::default(),
    };
    let id = s.append(sym("d"), None, prov.clone());
    assert_eq!(id, EntryId(4));
    assert_eq!(s.get(id).map(|e| &e.provenance), Some(&prov));
}

#[test]
fn parse_entries_are_keyed_by_position() {
    let (s, _) = abc();
    let entries = s.parse_entries();
    assert_eq!(entries.get(1), Some(&sym("a")));
    assert_eq!(entries.get(3), Some(&sym("c")));
    assert_eq!(entries.get(0), None);
    assert_eq!(entries.get(4), None);
}

#[test]
fn hash_n_on_the_author_line_reads_the_session() {
    let mut s = Session::new();
    typed(&mut s, add(vec![sym("a"), sym("b")]));
    let ctx = ParseContext {
        entries: s.parse_entries(),
        ..Default::default()
    };
    let parsed = parse("#1^2", &ctx).expect("#1 resolves");
    assert_eq!(parsed, pow(add(vec![sym("a"), sym("b")]), int(2)));
}
