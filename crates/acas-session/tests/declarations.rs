//! Declaration entries (implementation-plan P9.8a; ADR 0031 §7; derive-reference checks
//! 44–47): an entry whose expression is a declaration is of kind Declaration, and the
//! session's assumptions come from the declaration entries — each name's latest one wins, a
//! deleted entry no longer counts (the owner's choice; Derive keeps it until a reload, check
//! 47). They are spelled as the session settings' `assumptions` are (`x > 0`, `n integer`), so
//! the engine reads them unchanged: an interval gives its sign (it implies Real), Integer gives
//! `integer` and then the sign, Complex gives `complex`, and Real with All gives `real` (P).
//! The file needs no new field: the entry is its canonical text, so `format_version` stays 1
//! (P).

use acas_expr::Expr;
use acas_expr::build::*;
use acas_session::{EntryKind, FORMAT_VERSION, Provenance, Session, SessionSettings};

fn append(s: &mut Session, e: Expr) -> acas_session::EntryId {
    s.append(e, None, Provenance::Authored)
}

#[test]
fn a_declaration_entry_has_its_kind() {
    let mut s = Session::new();
    let id = append(&mut s, declare("x", "real", "positive"));
    assert_eq!(s.get(id).expect("entry").kind(), EntryKind::Declaration);
}

#[test]
fn no_declaration_gives_no_assumption() {
    let mut s = Session::new();
    append(&mut s, sym("x"));
    assert!(s.assumptions().is_empty());
}

#[test]
fn each_declaration_has_its_spelling() {
    for ((domain, interval), want) in [
        (("real", "all"), vec!["x real"]),
        (("real", "positive"), vec!["x > 0"]),
        (("real", "negative"), vec!["x < 0"]),
        (("real", "nonnegative"), vec!["x >= 0"]),
        (("real", "nonpositive"), vec!["x <= 0"]),
        (("integer", "all"), vec!["x integer"]),
        (("integer", "positive"), vec!["x integer", "x > 0"]),
        (("complex", "all"), vec!["x complex"]),
    ] {
        let mut s = Session::new();
        append(&mut s, declare("x", domain, interval));
        assert_eq!(s.assumptions(), want, "{domain} {interval}");
    }
}

#[test]
fn the_latest_declaration_of_a_name_wins() {
    let mut s = Session::new();
    append(&mut s, declare("x", "real", "positive"));
    append(&mut s, declare("y", "integer", "all"));
    let later = append(&mut s, declare("x", "real", "negative"));
    assert_eq!(s.assumptions(), ["y integer", "x < 0"]);
    s.delete(later).expect("delete");
    assert_eq!(s.assumptions(), ["x > 0", "y integer"]);
}

#[test]
fn deleting_the_only_declaration_drops_it() {
    let mut s = Session::new();
    let id = append(&mut s, declare("x", "real", "positive"));
    s.delete(id).expect("delete");
    assert!(s.assumptions().is_empty());
}

#[test]
fn undo_takes_the_declaration_back() {
    let mut s = Session::new();
    append(&mut s, declare("x", "real", "positive"));
    assert!(s.undo());
    assert!(s.assumptions().is_empty());
    assert!(s.redo());
    assert_eq!(s.assumptions(), ["x > 0"]);
}

#[test]
fn the_settings_own_assumptions_come_first() {
    let mut s = Session::with_settings(SessionSettings {
        assumptions: vec!["k > 0".to_string()],
        ..SessionSettings::default()
    });
    append(&mut s, declare("x", "real", "negative"));
    assert_eq!(s.assumptions(), ["k > 0", "x < 0"]);
}

#[test]
fn a_declaration_round_trips_through_the_file_at_version_1() {
    let mut s = Session::new();
    append(&mut s, declare("x", "real", "positive"));
    append(&mut s, abs_of_x());
    let text = s.to_json();
    assert!(text.contains("\"kind\": \"declaration\""), "{text}");
    assert!(text.contains("x :∈ Real (0, inf)"), "{text}");
    assert_eq!(FORMAT_VERSION, 1);
    let back = Session::from_json(&text).expect("loads");
    assert_eq!(back.assumptions(), ["x > 0"]);
    assert_eq!(back.entries().len(), 2);
    assert_eq!(back.entries()[0].kind(), EntryKind::Declaration);
}

fn abs_of_x() -> Expr {
    func("abs", vec![sym("x")])
}
