//! The definitions environment (implementation-plan P3.3; document-model.md §2.2). Deleting and
//! moving a definition are covered with entry editing (P3.5).

use std::collections::BTreeMap;

use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::names::UserName;
use acas_expr::parser::{ParseContext, parse};
use acas_session::{EntryId, Provenance, Session, SessionSettings};

fn typed(s: &mut Session, expr: Expr) -> EntryId {
    s.append(expr, None, Provenance::Authored)
}

#[test]
fn a_new_session_defines_nothing() {
    let s = Session::new();
    assert!(s.definitions().is_empty());
    assert_eq!(s.definitions().len(), 0);
    assert_eq!(s.definitions().get("a"), None);
    assert_eq!(s.definitions().user_names().get("a"), None);
}

#[test]
fn a_variable_definition() {
    let mut s = Session::new();
    let id = typed(&mut s, define(sym("a"), int(3)));
    let def = s.definitions().get("a").expect("a is defined");
    assert_eq!(def.id, id);
    assert_eq!(def.target, sym("a"));
    assert_eq!(def.value, int(3));
    assert_eq!(
        s.definitions().user_names().get("a"),
        Some(UserName::Variable)
    );
}

#[test]
fn a_function_definition() {
    let mut s = Session::new();
    let target = call("f", vec![sym("x"), sym("y")]);
    let value = mul(vec![sym("x"), sym("y")]);
    typed(&mut s, define(target.clone(), value.clone()));
    let def = s.definitions().get("f").expect("f is defined");
    assert_eq!(def.target, target);
    assert_eq!(def.value, value);
    assert_eq!(
        s.definitions().user_names().get("f"),
        Some(UserName::Function { arity: 2 })
    );
}

#[test]
fn the_later_definition_wins() {
    let mut s = Session::new();
    typed(&mut s, define(sym("a"), int(1)));
    let second = typed(&mut s, define(sym("a"), int(2)));
    assert_eq!(s.definitions().len(), 1);
    let def = s.definitions().get("a").expect("a is defined");
    assert_eq!(def.id, second);
    assert_eq!(def.value, int(2));
}

#[test]
fn a_later_function_replaces_a_variable() {
    let mut s = Session::new();
    typed(&mut s, define(sym("g"), int(1)));
    typed(&mut s, define(call("g", vec![sym("x")]), sym("x")));
    assert_eq!(
        s.definitions().user_names().get("g"),
        Some(UserName::Function { arity: 1 })
    );
}

#[test]
fn only_definition_entries_define() {
    let mut s = Session::new();
    typed(&mut s, eq(sym("a"), int(3)));
    typed(&mut s, add(vec![sym("b"), int(1)]));
    s.append_comment("c := 4".into());
    assert!(s.definitions().is_empty());
}

#[test]
fn a_definition_from_a_command_defines_too() {
    let mut s = Session::new();
    let first = typed(&mut s, define(sym("a"), add(vec![int(1), int(2)])));
    let prov = Provenance::Command {
        command: "algebra.simplify".into(),
        inputs: vec![first],
        selection: None,
        args: BTreeMap::new(),
        settings: SessionSettings::default(),
    };
    let result = s.append(define(sym("a"), int(3)), None, prov);
    assert_eq!(s.definitions().get("a").map(|d| d.id), Some(result));
}

#[test]
fn several_names_iterate_in_name_order() {
    let mut s = Session::new();
    typed(&mut s, define(sym("b"), int(2)));
    typed(&mut s, define(call("f", vec![sym("x")]), sym("x")));
    typed(&mut s, define(sym("a"), int(1)));
    let names: Vec<&str> = s.definitions().iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["a", "b", "f"]);
}

#[test]
fn user_names_reach_the_parser() {
    // N2: in character mode a user-defined name is known, so `2ab` is 2·ab, not 2·a·b
    let mut s = Session::new();
    typed(&mut s, define(sym("ab"), int(5)));
    let ctx = ParseContext {
        user_names: s.definitions().user_names().clone(),
        ..Default::default()
    };
    assert_eq!(parse("2ab", &ctx), Ok(mul(vec![int(2), sym("ab")])));
}
