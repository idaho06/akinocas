//! Undo and redo (implementation-plan P3.6; document-model.md §2.6): snapshots of the entries
//! and settings, every state change undoable, a cap of 500 steps.

use std::sync::Arc;

use acas_expr::Expr;
use acas_expr::build::*;
use acas_session::{AngleUnit, Body, EntryId, Provenance, Session, SessionSettings, UNDO_LIMIT};

/// One named change to a session.
type Step = (&'static str, Box<dyn Fn(&mut Session)>);

fn typed(s: &mut Session, expr: Expr) -> EntryId {
    s.append(expr, None, Provenance::Authored)
}

/// The entry names in display order, `?` for a comment.
fn order(s: &Session) -> Vec<String> {
    s.entries()
        .iter()
        .map(|e| match &e.body {
            Body::Expr(Expr::Sym(name)) => name.as_str().to_string(),
            Body::Expr(other) => format!("{other:?}"),
            Body::Comment(text) => format!("?{text}"),
        })
        .collect()
}

/// `#1 = a`, `#2 = b`, `#3 = c`, with the three appends in the history.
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
fn a_new_session_has_nothing_to_undo_or_redo() {
    let mut s = Session::new();
    assert!(!s.can_undo());
    assert!(!s.can_redo());
    assert!(!s.undo());
    assert!(!s.redo());
    assert_eq!(s, Session::new());
}

#[test]
fn undo_and_redo_an_append() {
    let mut s = Session::new();
    typed(&mut s, sym("a"));
    assert!(s.can_undo());
    assert!(s.undo());
    assert!(s.entries().is_empty());
    assert!(s.can_redo());
    assert!(s.redo());
    assert_eq!(order(&s), ["a"]);
    assert!(!s.can_redo());
}

#[test]
fn undo_steps_back_one_change_at_a_time() {
    let (mut s, _) = abc();
    assert!(s.undo());
    assert_eq!(order(&s), ["a", "b"]);
    assert!(s.undo());
    assert_eq!(order(&s), ["a"]);
    assert!(s.redo());
    assert_eq!(order(&s), ["a", "b"]);
}

#[test]
fn every_edit_is_undoable() {
    let (mut s, ids) = abc();
    let note = s.append_comment("draft".into());
    let steps: Vec<Step> = vec![
        (
            "insert",
            Box::new(|s| {
                s.insert_at(1, sym("x"), None, Provenance::Authored)
                    .map(drop)
                    .expect("insert")
            }),
        ),
        (
            "insert comment",
            Box::new(|s| {
                s.insert_comment_at(2, "n".into())
                    .map(drop)
                    .expect("insert")
            }),
        ),
        (
            "delete",
            Box::new(move |s| s.delete(ids[1]).map(drop).expect("delete")),
        ),
        (
            "move",
            Box::new(move |s| s.move_to(ids[2], 1).expect("move")),
        ),
        (
            "edit comment",
            Box::new(move |s| s.edit_comment(note, "final".into()).expect("edit")),
        ),
        (
            "settings",
            Box::new(|s| {
                s.set_settings(SessionSettings {
                    angle_unit: AngleUnit::Degree,
                    ..Default::default()
                })
            }),
        ),
    ];
    for (what, step) in steps {
        let before = s.clone();
        step(&mut s);
        assert_ne!(s, before, "{what} changed something");
        let after = s.clone();
        assert!(s.undo(), "{what} is undoable");
        assert_eq!(s, before, "undo of {what}");
        assert!(s.redo(), "{what} is redoable");
        assert_eq!(s, after, "redo of {what}");
        assert!(s.undo());
    }
}

#[test]
fn a_refused_edit_is_not_a_step() {
    let (mut s, _) = abc();
    assert!(s.delete(EntryId(99)).is_err());
    assert!(s.move_to(EntryId(99), 1).is_err());
    assert!(
        s.insert_at(9, sym("x"), None, Provenance::Authored)
            .is_err()
    );
    assert!(s.undo());
    assert_eq!(order(&s), ["a", "b"], "the undo took back the last append");
}

#[test]
fn a_new_change_clears_redo() {
    let (mut s, _) = abc();
    assert!(s.undo());
    assert!(s.can_redo());
    typed(&mut s, sym("d"));
    assert!(!s.can_redo());
    assert!(!s.redo());
    assert_eq!(order(&s), ["a", "b", "d"]);
}

#[test]
fn undo_never_reissues_an_id() {
    let (mut s, _) = abc();
    assert!(s.undo());
    let d = typed(&mut s, sym("d"));
    assert_eq!(d, EntryId(4), "id 3 was issued to `c` before the undo");
}

#[test]
fn undo_restores_the_definitions() {
    let mut s = Session::new();
    let first = typed(&mut s, define(sym("a"), int(1)));
    let second = typed(&mut s, define(sym("a"), int(2)));
    s.delete(second).expect("delete");
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(first));
    assert!(s.undo());
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(second));
    assert!(s.undo());
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(first));
    assert!(s.undo());
    assert!(s.definitions().is_empty());
}

#[test]
fn undo_shares_entries_instead_of_copying_them() {
    let (mut s, ids) = abc();
    let a: Arc<_> = s.entries()[0].clone();
    s.delete(ids[0]).expect("delete");
    assert!(s.undo());
    assert!(Arc::ptr_eq(&a, &s.entries()[0]));
}

#[test]
fn replacing_the_whole_session_is_undoable() {
    // what loading a file does (P3.7)
    let (mut s, _) = abc();
    let before = s.clone();
    let mut loaded = Session::new();
    loaded.append_comment("from a file".into());
    loaded.set_settings(SessionSettings {
        angle_unit: AngleUnit::Degree,
        ..Default::default()
    });
    s.replace_all(loaded);
    assert_eq!(order(&s), ["?from a file"]);
    assert_eq!(s.settings().angle_unit, AngleUnit::Degree);
    assert!(s.undo());
    assert_eq!(s, before);
}

#[test]
fn ids_after_a_replace_stay_unique() {
    // the replacing session issued only id 1, but this session had issued 1–3: undo would bring
    // those back, so the next id must be above both
    let (mut s, _) = abc();
    let mut loaded = Session::new();
    typed(&mut loaded, sym("x"));
    s.replace_all(loaded);
    assert_eq!(typed(&mut s, sym("y")), EntryId(4));
}

#[test]
fn the_history_is_capped() {
    let mut s = Session::new();
    for i in 0..=UNDO_LIMIT {
        typed(&mut s, int(i as u64));
    }
    let mut undone = 0;
    while s.undo() {
        undone += 1;
    }
    assert_eq!(UNDO_LIMIT, 500);
    assert_eq!(undone, UNDO_LIMIT);
    assert_eq!(s.entries().len(), 1, "the oldest step fell off");
}

#[test]
fn equality_compares_the_document_not_the_history() {
    // equal settings and entries are equal sessions, whatever their history or id counter:
    // undo keeps the counter up, so an undone session must still equal its earlier self
    let mut s = Session::new();
    typed(&mut s, sym("a"));
    let b = typed(&mut s, sym("b"));
    s.delete(b).expect("delete");
    let mut t = Session::new();
    typed(&mut t, sym("a"));
    assert_eq!(s, t);
    assert!(s.can_undo());
    typed(&mut t, sym("z"));
    assert_ne!(s, t);
}
