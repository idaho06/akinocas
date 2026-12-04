//! Session settings (implementation-plan P3.1; document-model.md §3; ADR 0021 §11).

use acas_expr::build::*;
use acas_expr::parser::{ImplicitMul, InputMode};
use acas_session::{AngleUnit, Domain, Provenance, Session, SessionSettings};

fn non_default() -> SessionSettings {
    SessionSettings {
        input_mode: InputMode::Word,
        implicit_mul: ImplicitMul::Tight,
        domain: Domain::Complex,
        angle_unit: AngleUnit::Degree,
        assumptions: vec!["x > 0".into()],
    }
}

#[test]
fn defaults_follow_document_model() {
    let s = SessionSettings::default();
    assert_eq!(s.input_mode, InputMode::Character);
    assert_eq!(s.implicit_mul, ImplicitMul::Normal);
    assert_eq!(s.domain, Domain::Real);
    // ADR 0021 §11: radians, as in Derive 3.14
    assert_eq!(s.angle_unit, AngleUnit::Radian);
    assert!(s.assumptions.is_empty());
}

#[test]
fn enum_defaults() {
    assert_eq!(Domain::default(), Domain::Real);
    assert_eq!(AngleUnit::default(), AngleUnit::Radian);
}

#[test]
fn new_session_has_default_settings() {
    assert_eq!(Session::new().settings(), &SessionSettings::default());
}

#[test]
fn set_settings_replaces_all_of_them() {
    let mut s = Session::new();
    s.set_settings(non_default());
    assert_eq!(s.settings(), &non_default());
    s.set_settings(SessionSettings::default());
    assert_eq!(s.settings(), &SessionSettings::default());
}

#[test]
fn set_settings_leaves_entries_alone() {
    let mut s = Session::new();
    let id = s.append(sym("x"), Some("x".into()), Provenance::Authored);
    let before = s.entries().to_vec();
    s.set_settings(non_default());
    assert_eq!(s.entries(), &before[..]);
    // ids keep counting from where they were
    let next = s.append(sym("y"), None, Provenance::Authored);
    assert_eq!(next.0, id.0 + 1);
}

#[test]
fn settings_are_part_of_session_equality() {
    let a = Session::new();
    let mut b = Session::new();
    assert_eq!(a, b);
    b.set_settings(non_default());
    assert_ne!(a, b);
}
