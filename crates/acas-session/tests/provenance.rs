//! Full provenance and the status-line origin text (implementation-plan P3.2;
//! document-model.md §1, §3; ADR 0019; ADR 0021 §1).

use std::collections::BTreeMap;

use acas_expr::Path;
use acas_expr::build::*;
use acas_session::{AngleUnit, ArgValue, EntryId, Provenance, Session, SessionSettings};

/// The display name the app gives a command id (the registry arrives in Phase 5).
fn name(command: &str) -> &str {
    match command {
        "algebra.simplify" => "Simplify",
        "calculus.diff" => "Differentiate",
        other => other,
    }
}

fn command(command: &str, inputs: Vec<EntryId>, selection: Option<Path>) -> Provenance {
    Provenance::Command {
        command: command.into(),
        inputs,
        selection,
        args: BTreeMap::new(),
        settings: SessionSettings::default(),
    }
}

/// `#1 = a`, `#2 = b`.
fn two() -> (Session, EntryId, EntryId) {
    let mut s = Session::new();
    let a = s.append(sym("a"), None, Provenance::Authored);
    let b = s.append(sym("b"), None, Provenance::Authored);
    (s, a, b)
}

#[test]
fn command_provenance_keeps_args_and_settings() {
    let mut args = BTreeMap::new();
    args.insert("var".to_string(), ArgValue::Text("x".into()));
    args.insert("order".to_string(), ArgValue::Int(2));
    args.insert("point".to_string(), ArgValue::Expr(div(int(1), int(2))));
    let settings = SessionSettings {
        angle_unit: AngleUnit::Degree,
        ..Default::default()
    };
    let prov = Provenance::Command {
        command: "calculus.diff".into(),
        inputs: vec![EntryId(1)],
        selection: Some(Path(vec![0])),
        args: args.clone(),
        settings: settings.clone(),
    };
    let (mut s, ..) = two();
    let id = s.append(sym("d"), None, prov.clone());
    let Some(Provenance::Command {
        args: kept_args,
        settings: kept_settings,
        ..
    }) = s.get(id).map(|e| &e.provenance)
    else {
        panic!("command provenance expected");
    };
    assert_eq!(kept_args, &args);
    assert_eq!(kept_settings, &settings);
}

#[test]
fn a_typed_entry_reads_typed() {
    let (s, a, _) = two();
    assert_eq!(s.origin_text(a, name).as_deref(), Some("typed"));
}

#[test]
fn a_comment_reads_typed() {
    let mut s = Session::new();
    let note = s.append_comment("note".into());
    assert_eq!(s.origin_text(note, name).as_deref(), Some("typed"));
}

#[test]
fn a_command_reads_its_name_and_input_positions() {
    let (mut s, a, _) = two();
    let id = s.append(sym("c"), None, command("algebra.simplify", vec![a], None));
    assert_eq!(s.origin_text(id, name).as_deref(), Some("Simplify(#1)"));
}

#[test]
fn a_selection_primes_the_input() {
    // ADR 0021 §1: `Simplify(#18')` when the command ran on a part of #18
    let (mut s, _, b) = two();
    let prov = command("algebra.simplify", vec![b], Some(Path(vec![1, 0])));
    let id = s.append(sym("c"), None, prov);
    assert_eq!(s.origin_text(id, name).as_deref(), Some("Simplify(#2')"));
}

#[test]
fn the_whole_entry_as_selection_is_still_a_part() {
    // an explicit empty path is a selection of the root, recorded as such
    let (mut s, a, _) = two();
    let prov = command("calculus.diff", vec![a], Some(Path(vec![])));
    let id = s.append(sym("c"), None, prov);
    assert_eq!(
        s.origin_text(id, name).as_deref(),
        Some("Differentiate(#1')")
    );
}

#[test]
fn several_inputs_prime_only_the_first() {
    // the selection belongs to the entry the command ran on, the first input
    let (mut s, a, b) = two();
    let id = s.append(
        sym("c"),
        None,
        command("algebra.solve", vec![a, b], Some(Path(vec![0]))),
    );
    assert_eq!(
        s.origin_text(id, name).as_deref(),
        Some("algebra.solve(#1', #2)")
    );
}

#[test]
fn an_input_no_longer_in_the_session_reads_hash_question_mark() {
    let (mut s, a, _) = two();
    let prov = command("algebra.simplify", vec![EntryId(99), a], None);
    let id = s.append(sym("c"), None, prov);
    assert_eq!(s.origin_text(id, name).as_deref(), Some("Simplify(#?, #1)"));
}

#[test]
fn an_unknown_id_has_no_origin() {
    let (s, ..) = two();
    assert_eq!(s.origin_text(EntryId(42), name), None);
}
