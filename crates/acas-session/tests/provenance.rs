//! Full provenance and the status-line origin text (implementation-plan P3.2;
//! document-model.md §1, §3; ADR 0019; ADR 0021 §1).

use std::collections::BTreeMap;

use acas_expr::Path;
use acas_expr::build::*;
use acas_session::{AngleUnit, ArgValue, EntryId, Provenance, Session, SessionSettings};

mod common;
use common::{command, name};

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

#[test]
fn a_command_on_a_typed_expression_reads_typed() {
    // ADR 0027 §21, derive-reference check 25: Derive's `Simp(User)`. A command run on an
    // expression typed into its form records no input entry.
    let (mut s, ..) = two();
    let id = s.append(sym("c"), None, command("algebra.simplify", vec![], None));
    assert_eq!(s.origin_text(id, name).as_deref(), Some("Simplify(typed)"));
}

/// A command's provenance whose results were simplified after it ran (Ctrl+Enter, ADR 0027
/// §20): the argument `then` names the outer command.
fn then_simplify(command_id: &str, inputs: Vec<EntryId>, selection: Option<Path>) -> Provenance {
    let mut prov = command(command_id, inputs, selection);
    if let Provenance::Command { args, .. } = &mut prov {
        args.insert(
            "then".to_string(),
            ArgValue::Text("algebra.simplify".into()),
        );
    }
    prov
}

#[test]
fn run_and_simplify_wraps_the_command_in_simplify() {
    // derive-reference check 22: Derive's `Simp(Int(#1,x))`.
    let (mut s, a, b) = two();
    let id = s.append(
        sym("c"),
        None,
        then_simplify("calculus.diff", vec![a], None),
    );
    assert_eq!(
        s.origin_text(id, name).as_deref(),
        Some("Simplify(Differentiate(#1))")
    );
    let id = s.append(
        sym("d"),
        None,
        then_simplify("calculus.diff", vec![b], Some(Path(vec![0]))),
    );
    assert_eq!(
        s.origin_text(id, name).as_deref(),
        Some("Simplify(Differentiate(#2'))")
    );
    let id = s.append(sym("e"), None, then_simplify("calculus.diff", vec![], None));
    assert_eq!(
        s.origin_text(id, name).as_deref(),
        Some("Simplify(Differentiate(typed))")
    );
}
