//! What holds at an entry: the definitions and the assumptions of the declarations above it, the
//! nearest one of a name winning. With no entry, everything in the session holds.

use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::names::UserName;
use acas_session::{EntryId, Session, SessionSettings};

mod common;
use common::typed;

/// The value `name` is defined with at `entry`.
fn value(s: &Session, entry: Option<EntryId>, name: &str) -> Option<Expr> {
    s.definitions_for(entry)
        .get(name)
        .map(|definition| definition.value.clone())
}

#[test]
fn a_definition_holds_below_its_entry() {
    let targets = [
        (sym("a"), int(3), "a"),
        (call("f", vec![sym("x")]), pow(sym("x"), int(2)), "f"),
        (sym("v"), vector(vec![int(1), int(2)]), "v"),
        (
            sym("m"),
            matrix(vec![vec![int(1), int(2)], vec![int(3), int(4)]]),
            "m",
        ),
    ];
    for (target, wanted, name) in targets {
        let mut s = Session::new();
        let above = typed(&mut s, sym("y"));
        let definition = typed(&mut s, define(target, wanted.clone()));
        let below = typed(&mut s, sym("z"));
        assert_eq!(value(&s, Some(above), name), None, "{name}");
        assert_eq!(value(&s, Some(definition), name), None, "{name} itself");
        assert_eq!(value(&s, Some(below), name), Some(wanted.clone()), "{name}");
        assert_eq!(value(&s, None, name), Some(wanted), "{name}");
    }
}

#[test]
fn the_nearest_definition_above_wins() {
    let mut s = Session::new();
    typed(&mut s, define(sym("a"), int(1)));
    let first = typed(&mut s, sym("x"));
    let second = typed(&mut s, define(sym("a"), int(2)));
    let last = typed(&mut s, sym("x"));
    assert_eq!(value(&s, Some(first), "a"), Some(int(1)));
    assert_eq!(value(&s, Some(second), "a"), Some(int(1)));
    assert_eq!(value(&s, Some(last), "a"), Some(int(2)));
    assert_eq!(value(&s, None, "a"), Some(int(2)));
}

#[test]
fn a_declaration_holds_below_its_entry() {
    let mut s = Session::new();
    let above = typed(&mut s, sym("x"));
    let positive = typed(&mut s, declare("x", "real", "positive"));
    let between = typed(&mut s, sym("x"));
    typed(&mut s, declare("n", "integer", "all"));
    typed(&mut s, declare("x", "real", "negative"));
    let below = typed(&mut s, sym("x"));
    assert!(s.assumptions_for(Some(above)).is_empty());
    assert!(s.assumptions_for(Some(positive)).is_empty());
    assert_eq!(s.assumptions_for(Some(between)), ["x > 0"]);
    assert_eq!(s.assumptions_for(Some(below)), ["n integer", "x < 0"]);
    assert_eq!(s.assumptions_for(None), ["n integer", "x < 0"]);
    assert_eq!(s.assumptions_for(None), s.assumptions());
}

#[test]
fn moving_an_entry_changes_what_holds_there() {
    let mut s = Session::new();
    let entry = typed(&mut s, sym("x"));
    typed(&mut s, define(sym("a"), int(3)));
    typed(&mut s, declare("x", "real", "positive"));
    s.move_to(entry, 2).expect("moves below the definition");
    assert_eq!(value(&s, Some(entry), "a"), Some(int(3)));
    assert!(s.assumptions_for(Some(entry)).is_empty());
    s.move_to(entry, 3).expect("moves below the declaration");
    assert_eq!(s.assumptions_for(Some(entry)), ["x > 0"]);
    assert!(s.undo());
    assert!(s.assumptions_for(Some(entry)).is_empty());
    assert!(s.undo());
    assert_eq!(value(&s, Some(entry), "a"), None);
}

#[test]
fn deleting_a_declaration_brings_back_the_one_above_it() {
    let mut s = Session::new();
    typed(&mut s, declare("x", "real", "positive"));
    typed(&mut s, define(sym("a"), int(1)));
    let declaration = typed(&mut s, declare("x", "real", "negative"));
    let definition = typed(&mut s, define(sym("a"), int(2)));
    let entry = typed(&mut s, sym("x"));
    s.delete(declaration).expect("deletes");
    s.delete(definition).expect("deletes");
    assert_eq!(s.assumptions_for(Some(entry)), ["x > 0"]);
    assert_eq!(value(&s, Some(entry), "a"), Some(int(1)));
}

#[test]
fn an_entry_that_is_gone_reads_the_whole_session() {
    let mut s = Session::new();
    let entry = typed(&mut s, sym("x"));
    typed(&mut s, define(sym("a"), int(3)));
    typed(&mut s, declare("x", "real", "positive"));
    s.delete(entry).expect("deletes");
    assert_eq!(value(&s, Some(entry), "a"), Some(int(3)));
    assert_eq!(s.assumptions_for(Some(entry)), ["x > 0"]);
}

#[test]
fn the_settings_own_assumptions_hold_everywhere() {
    let mut s = Session::with_settings(SessionSettings {
        assumptions: vec!["k > 0".to_string()],
        ..SessionSettings::default()
    });
    let entry = typed(&mut s, sym("x"));
    typed(&mut s, declare("x", "real", "negative"));
    assert_eq!(s.assumptions_for(Some(entry)), ["k > 0"]);
    assert_eq!(s.assumptions_for(None), ["k > 0", "x < 0"]);
}

#[test]
fn the_parser_knows_every_name_of_the_session() {
    let mut s = Session::new();
    typed(&mut s, sym("y"));
    typed(&mut s, define(call("f", vec![sym("x")]), sym("x")));
    assert_eq!(
        s.parse_context().user_names.get("f"),
        Some(UserName::Function { arity: 1 })
    );
}

#[test]
fn a_declaration_replaces_the_settings_assumptions_of_its_name() {
    let mut s = Session::new();
    s.set_settings(SessionSettings {
        assumptions: ["x > 0", "x1 > 2", " x<5", "n integer"]
            .map(String::from)
            .to_vec(),
        ..SessionSettings::default()
    });
    let above = typed(&mut s, sym("y"));
    typed(&mut s, declare("x", "real", "negative"));
    let below = typed(&mut s, sym("z"));
    typed(&mut s, declare("n", "complex", "all"));
    assert_eq!(
        s.assumptions_for(Some(above)),
        ["x > 0", "x1 > 2", " x<5", "n integer"]
    );
    assert_eq!(
        s.assumptions_for(Some(below)),
        ["x1 > 2", "n integer", "x < 0"]
    );
    assert_eq!(s.assumptions(), ["x1 > 2", "x < 0", "n complex"]);
}
