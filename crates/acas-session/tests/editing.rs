//! Inserting, deleting, moving and editing entries (implementation-plan P3.5;
//! document-model.md §1, §2.2; ADR 0021 §4): positions `#n` change, ids never do.

use std::collections::BTreeMap;

use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::parser::parse;
use acas_session::{Body, EditError, EntryId, Provenance, Session, SessionSettings};

fn typed(s: &mut Session, expr: Expr) -> EntryId {
    s.append(expr, None, Provenance::Authored)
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

/// The expressions in display order, `?` for a comment.
fn order(s: &Session) -> Vec<String> {
    s.entries()
        .iter()
        .map(|e| match &e.body {
            Body::Expr(Expr::Sym(name)) => name.as_str().to_string(),
            Body::Expr(other) => format!("{other:?}"),
            Body::Comment(_) => "?".to_string(),
        })
        .collect()
}

fn simplify_of(input: EntryId) -> Provenance {
    Provenance::Command {
        command: "algebra.simplify".into(),
        inputs: vec![input],
        selection: None,
        args: BTreeMap::new(),
        settings: SessionSettings::default(),
    }
}

fn name(command: &str) -> &str {
    match command {
        "algebra.simplify" => "Simplify",
        other => other,
    }
}

// ---- insert ----

#[test]
fn insert_at_the_top_shifts_the_rest_down() {
    let (mut s, ids) = abc();
    let x = s
        .insert_at(1, sym("x"), Some("x".into()), Provenance::Authored)
        .expect("position 1 exists");
    assert_eq!(order(&s), ["x", "a", "b", "c"]);
    assert_eq!(x, EntryId(4), "a new id, never a reused one");
    assert_eq!(s.position_of(x), Some(1));
    assert_eq!(s.position_of(ids[0]), Some(2));
    assert_eq!(s.get(x).and_then(|e| e.input.as_deref()), Some("x"));
}

#[test]
fn insert_after_the_last_is_an_append() {
    let (mut s, _) = abc();
    s.insert_at(4, sym("x"), None, Provenance::Authored)
        .expect("one past the end");
    assert_eq!(order(&s), ["a", "b", "c", "x"]);
}

#[test]
fn insert_outside_the_list_is_refused() {
    let (mut s, _) = abc();
    let before = s.clone();
    assert_eq!(
        s.insert_at(0, sym("x"), None, Provenance::Authored),
        Err(EditError::NoSuchPosition(0))
    );
    assert_eq!(
        s.insert_at(5, sym("x"), None, Provenance::Authored),
        Err(EditError::NoSuchPosition(5))
    );
    assert_eq!(s, before, "nothing changed");
}

#[test]
fn a_comment_can_be_inserted() {
    let (mut s, _) = abc();
    let note = s
        .insert_comment_at(2, "next: factor".into())
        .expect("position 2");
    assert_eq!(order(&s), ["a", "?", "b", "c"]);
    assert_eq!(
        s.get(note).map(|e| &e.body),
        Some(&Body::Comment("next: factor".into()))
    );
}

#[test]
fn hash_n_follows_the_new_positions() {
    let (mut s, _) = abc();
    s.insert_at(1, sym("x"), None, Provenance::Authored)
        .expect("position 1");
    assert_eq!(parse("#2", &s.parse_context()), Ok(sym("a")));
}

// ---- delete ----

#[test]
fn delete_removes_and_shifts_the_rest_up() {
    let (mut s, ids) = abc();
    let removed = s.delete(ids[0]).expect("a is there");
    assert_eq!(removed.id, ids[0]);
    assert_eq!(order(&s), ["b", "c"]);
    assert_eq!(s.position_of(ids[1]), Some(1));
    assert_eq!(s.get(ids[0]), None);
}

#[test]
fn ids_are_not_reused_after_a_delete() {
    let (mut s, ids) = abc();
    s.delete(ids[2]).expect("c is there");
    assert_eq!(typed(&mut s, sym("d")), EntryId(4));
}

#[test]
fn delete_an_unknown_id_is_refused() {
    let (mut s, ids) = abc();
    assert_eq!(
        s.delete(EntryId(9)).map(|e| e.id),
        Err(EditError::NoSuchEntry(EntryId(9)))
    );
    s.delete(ids[1]).expect("first delete");
    assert_eq!(
        s.delete(ids[1]).map(|e| e.id),
        Err(EditError::NoSuchEntry(ids[1]))
    );
}

#[test]
fn provenance_keeps_ids_across_edits() {
    let (mut s, ids) = abc();
    let result = s.append(sym("b2"), None, simplify_of(ids[1]));
    assert_eq!(s.origin_text(result, name).as_deref(), Some("Simplify(#2)"));
    s.insert_at(1, sym("x"), None, Provenance::Authored)
        .expect("position 1");
    assert_eq!(s.origin_text(result, name).as_deref(), Some("Simplify(#3)"));
    s.delete(ids[1]).expect("b is there");
    assert_eq!(s.origin_text(result, name).as_deref(), Some("Simplify(#?)"));
}

// ---- move ----

#[test]
fn move_to_an_earlier_position() {
    let (mut s, ids) = abc();
    s.move_to(ids[2], 1).expect("c to the top");
    assert_eq!(order(&s), ["c", "a", "b"]);
    assert_eq!(s.position_of(ids[2]), Some(1));
}

#[test]
fn move_to_a_later_position() {
    let (mut s, ids) = abc();
    s.move_to(ids[0], 3).expect("a to the bottom");
    assert_eq!(order(&s), ["b", "c", "a"]);
    s.move_to(ids[0], 2).expect("a to the middle");
    assert_eq!(order(&s), ["b", "a", "c"]);
}

#[test]
fn move_to_its_own_position_changes_nothing() {
    let (mut s, ids) = abc();
    let before = s.clone();
    s.move_to(ids[1], 2).expect("b stays");
    assert_eq!(s, before);
}

#[test]
fn move_outside_the_list_or_of_an_unknown_id_is_refused() {
    let (mut s, ids) = abc();
    let before = s.clone();
    assert_eq!(s.move_to(ids[0], 0), Err(EditError::NoSuchPosition(0)));
    assert_eq!(s.move_to(ids[0], 4), Err(EditError::NoSuchPosition(4)));
    assert_eq!(
        s.move_to(EntryId(9), 1),
        Err(EditError::NoSuchEntry(EntryId(9)))
    );
    assert_eq!(s, before);
}

// ---- edit a comment ----

#[test]
fn a_comments_text_can_be_edited() {
    let (mut s, _) = abc();
    let note = s.append_comment("draft".into());
    s.edit_comment(note, "final".into()).expect("a comment");
    let entry = s.get(note).expect("still there");
    assert_eq!(entry.body, Body::Comment("final".into()));
    assert_eq!(s.position_of(note), Some(4), "same id, same place");
}

#[test]
fn an_expression_is_a_snapshot_and_cannot_be_edited() {
    let (mut s, ids) = abc();
    let before = s.clone();
    assert_eq!(
        s.edit_comment(ids[0], "x".into()),
        Err(EditError::NotAComment(ids[0]))
    );
    assert_eq!(
        s.edit_comment(EntryId(9), "x".into()),
        Err(EditError::NoSuchEntry(EntryId(9)))
    );
    assert_eq!(s, before);
}

// ---- definitions follow the edits (document-model §2.2) ----

#[test]
fn deleting_a_definition_removes_it() {
    let mut s = Session::new();
    let def = typed(&mut s, define(sym("a"), int(1)));
    s.delete(def).expect("the definition");
    assert!(s.definitions().is_empty());
    assert_eq!(s.definitions().user_names().get("a"), None);
}

#[test]
fn deleting_the_later_definition_brings_back_the_earlier() {
    let mut s = Session::new();
    let first = typed(&mut s, define(sym("a"), int(1)));
    let second = typed(&mut s, define(sym("a"), int(2)));
    s.delete(second).expect("the later one");
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(first));
}

#[test]
fn the_later_position_wins_after_a_move() {
    let mut s = Session::new();
    let first = typed(&mut s, define(sym("a"), int(1)));
    let second = typed(&mut s, define(sym("a"), int(2)));
    s.move_to(first, 2).expect("first below second");
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(first));
    s.move_to(first, 1).expect("back on top");
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(second));
}

#[test]
fn inserting_an_earlier_definition_does_not_win() {
    let mut s = Session::new();
    let later = typed(&mut s, define(sym("a"), int(2)));
    s.insert_at(1, define(sym("a"), int(1)), None, Provenance::Authored)
        .expect("position 1");
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(later));
}
