//! Appending several entries at once: their order and ids, the definitions they make, and the
//! single undo step.

use acas_expr::build::*;
use acas_expr::parse_canonical;
use acas_session::{Body, Provenance, Session};

fn bodies() -> Vec<Body> {
    vec![
        Body::Comment("## Areas".to_string()),
        Body::Expr(parse_canonical("square(a) := a^2").expect("parses")),
        Body::Expr(parse_canonical("G_N := 2").expect("parses")),
    ]
}

#[test]
fn the_bodies_are_appended_in_order_as_authored_entries() {
    let mut s = Session::new();
    let first = s.append(sym("x"), None, Provenance::Authored);
    let ids = s.append_all(bodies());
    assert_eq!(ids.len(), 3);
    assert!(first < ids[0] && ids[0] < ids[1] && ids[1] < ids[2]);
    let appended = &s.entries()[1..];
    for ((entry, id), body) in appended.iter().zip(&ids).zip(bodies()) {
        assert_eq!(entry.id, *id);
        assert_eq!(entry.body, body);
        assert_eq!(entry.input, None);
        assert_eq!(entry.provenance, Provenance::Authored);
    }
    assert!(s.definitions().get("square").is_some());
    assert!(s.definitions().get("G_N").is_some());
    let next = s.append(sym("y"), None, Provenance::Authored);
    assert!(next > ids[2]);
}

#[test]
fn they_are_one_undo_step() {
    let mut s = Session::new();
    s.append(sym("x"), None, Provenance::Authored);
    let before = s.entries().to_vec();
    s.append_all(bodies());
    let after = s.entries().to_vec();
    assert!(s.undo());
    assert_eq!(s.entries(), before);
    assert!(s.definitions().get("square").is_none());
    assert!(s.redo());
    assert_eq!(s.entries(), after);
}

#[test]
fn an_empty_list_changes_nothing() {
    let mut s = Session::new();
    assert!(s.append_all(Vec::new()).is_empty());
    assert!(!s.can_undo());
    assert_eq!(s, Session::new());
}
