//! Declaration entries with an interval of exact bounds (`b :∈ Real (1, inf)`): the session
//! spells one assumption per finite end — `b > 1`, `b >= 1/2`, `b < 5`, `b <= -2`, two for a
//! two-sided interval, the rational value in lowest terms — after the domain's own (`n integer`).
//! The declaration is its canonical text in the file, so an interval survives a save and load.

use acas_expr::Expr;
use acas_expr::parser::{ParseContext, parse};
use acas_session::{EntryKind, Provenance, Session};

/// The declaration `text`, read as typed.
fn decl(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn append(s: &mut Session, text: &str) -> acas_session::EntryId {
    s.append(decl(text), None, Provenance::Authored)
}

#[test]
fn each_range_has_its_spelling() {
    for (text, want) in [
        ("b :∈ Real (1, inf)", vec!["b > 1"]),
        ("b :∈ Real [1, inf)", vec!["b >= 1"]),
        ("b :∈ Real (-inf, 5]", vec!["b <= 5"]),
        ("b :∈ Real (-inf, -2)", vec!["b < -2"]),
        ("b :∈ Real (-3, inf)", vec!["b > -3"]),
        ("b :∈ Real (-1/2, 3)", vec!["b > -1/2", "b < 3"]),
        ("b :∈ Real [0.5, 2.5]", vec!["b >= 1/2", "b <= 5/2"]),
        ("b :∈ Real (0, 1)", vec!["b > 0", "b < 1"]),
        ("b :∈ Real [0, 5)", vec!["b >= 0", "b < 5"]),
        ("b :∈ Real (6/4, inf)", vec!["b > 3/2"]),
        ("n :∈ Integer [1, inf)", vec!["n integer", "n >= 1"]),
        (
            "n :∈ Integer (-2, 7]",
            vec!["n integer", "n > -2", "n <= 7"],
        ),
        ("b :∈ Real (-inf, inf)", vec!["b real"]),
    ] {
        let mut s = Session::new();
        append(&mut s, text);
        assert_eq!(s.assumptions(), want, "{text}");
    }
}

#[test]
fn a_range_entry_is_a_declaration() {
    let mut s = Session::new();
    let id = append(&mut s, "b :∈ Real (1, inf)");
    assert_eq!(s.get(id).expect("entry").kind(), EntryKind::Declaration);
}

#[test]
fn declaration_of_says_range() {
    let mut s = Session::new();
    append(&mut s, "b :∈ Real (1, inf)");
    assert_eq!(s.declaration_of("b"), Some(("real", "range")));
    assert_eq!(s.declaration_of("c"), None);
}

#[test]
fn the_latest_declaration_of_a_name_wins_over_a_range() {
    let mut s = Session::new();
    append(&mut s, "b :∈ Real (1, inf)");
    append(&mut s, "c :∈ Integer");
    let later = append(&mut s, "b :∈ Real (-inf, 0)");
    assert_eq!(s.assumptions(), ["c integer", "b < 0"]);
    s.delete(later).expect("delete");
    assert_eq!(s.assumptions(), ["b > 1", "c integer"]);
    let again = append(&mut s, "b :∈ Real (2, 3)");
    assert_eq!(s.assumptions(), ["c integer", "b > 2", "b < 3"]);
    s.delete(again).expect("delete");
    assert_eq!(s.assumptions(), ["b > 1", "c integer"]);
}

#[test]
fn undo_takes_a_range_back() {
    let mut s = Session::new();
    append(&mut s, "b :∈ Real (1, inf)");
    assert!(s.undo());
    assert!(s.assumptions().is_empty());
    assert!(s.redo());
    assert_eq!(s.assumptions(), ["b > 1"]);
}

#[test]
fn a_range_round_trips_through_the_file() {
    let mut s = Session::new();
    append(&mut s, "b :∈ Real (1, inf)");
    append(&mut s, "n :∈ Integer [-1/2, 7)");
    let text = s.to_json().expect("serializes");
    assert!(text.contains("b :∈ Real (1, inf)"), "{text}");
    assert!(text.contains("n :∈ Integer [-1/2, 7)"), "{text}");
    let back = Session::from_json(&text).expect("loads");
    assert_eq!(back.assumptions(), s.assumptions());
    assert_eq!(back.entries().len(), 2);
    assert_eq!(back.entries()[0].kind(), EntryKind::Declaration);
    assert_eq!(back.declaration_of("b"), Some(("real", "range")));
}

#[test]
fn the_settings_own_assumptions_still_come_first() {
    let mut s = Session::with_settings(acas_session::SessionSettings {
        assumptions: vec!["k > 0".to_string()],
        ..acas_session::SessionSettings::default()
    });
    append(&mut s, "b :∈ Real (1, 5)");
    assert_eq!(s.assumptions(), ["k > 0", "b > 1", "b < 5"]);
}
