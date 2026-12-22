//! Loading a library topic into the session: the entries it adds, what it skips, the clashes
//! that add nothing, and the status message.

mod common;
use common::*;

use acas_commands::library;
use acas_commands::{Action, AppState, CommandId, Item, Library, MessageKind, Mode, Topic, update};
use acas_expr::parser::InputMode;
use acas_expr::{parse_canonical, print_canonical};
use acas_session::{Body, Provenance, Session};

fn load(state: &mut AppState, id: &str) {
    let effects = update(state, &registry(), Action::LibraryLoad(id.to_string()));
    assert!(effects.is_empty(), "{effects:?}");
}

fn triangles() -> Topic {
    let library = Library::embedded().expect("the embedded catalog decodes");
    library.topic("triangles").expect("the topic").clone()
}

/// The canonical text of each entry; a comment reads `"` and its text.
fn texts(state: &AppState) -> Vec<String> {
    state
        .session
        .entries()
        .iter()
        .map(|entry| match &entry.body {
            Body::Comment(text) => format!("\"{text}"),
            Body::Expr(expr) => print_canonical(expr),
        })
        .collect()
}

/// The texts loading `topic` into an empty session gives.
fn all_of(topic: &Topic) -> Vec<String> {
    let header = format!("\"## {}", topic.title);
    let items = topic.items.iter().map(|item| match item {
        Item::Comment(text) => format!("\"{text}"),
        Item::Entry { expr, .. } => print_canonical(expr),
    });
    std::iter::once(header).chain(items).collect()
}

fn append(state: &mut AppState, text: &str) {
    let expr = parse_canonical(text).expect("parses");
    state.session.append(expr, None, Provenance::Authored);
}

#[track_caller]
fn message(state: &AppState, kind: MessageKind, text: &str) {
    let message = state.message.as_ref().expect("a message");
    assert_eq!((&message.kind, message.text.as_str()), (&kind, text));
}

#[test]
fn a_topic_is_appended_under_its_title() {
    let mut state = AppState::new();
    append(&mut state, "x");
    load(&mut state, "triangles");
    let mut expected = vec!["x".to_string()];
    expected.extend(all_of(&triangles()));
    assert_eq!(texts(&state), expected);
    for entry in &state.session.entries()[1..] {
        assert_eq!(entry.input, None);
        assert_eq!(entry.provenance, Provenance::Authored);
    }
    assert_eq!(state.highlight, Some(state.session.entries()[1].id));
    message(&state, MessageKind::Info, "Triangles: 9 definitions added");
}

#[test]
fn a_load_is_one_undo_step() {
    let mut state = AppState::new();
    load(&mut state, "triangles");
    let loaded = texts(&state);
    assert!(state.session.undo());
    assert!(state.session.entries().is_empty());
    assert!(state.session.redo());
    assert_eq!(texts(&state), loaded);
}

#[test]
fn a_topic_already_in_the_session_adds_nothing() {
    let mut state = AppState::new();
    load(&mut state, "triangles");
    let before = state.session.clone();
    load(&mut state, "triangles");
    assert_eq!(state.session, before);
    message(
        &state,
        MessageKind::Info,
        "Triangles: already in the session",
    );
}

#[test]
fn a_definition_already_there_is_skipped() {
    let mut state = AppState::new();
    append(&mut state, "hypotenuse(a, b) := sqrt(a^2 + b^2)");
    load(&mut state, "triangles");
    let texts = texts(&state);
    let count = texts
        .iter()
        .filter(|t| t.starts_with("hypotenuse("))
        .count();
    assert_eq!(count, 1);
    assert_eq!(texts.len(), all_of(&triangles()).len());
    message(
        &state,
        MessageKind::Info,
        "Triangles: 8 definitions added, 1 already in the session",
    );
}

#[test]
fn a_deleted_definition_comes_back() {
    let mut state = AppState::new();
    load(&mut state, "triangles");
    let heron = state.session.definitions().get("heron").expect("heron").id;
    state.session.delete(heron).expect("the entry exists");
    load(&mut state, "triangles");
    assert!(state.session.definitions().get("heron").is_some());
    message(
        &state,
        MessageKind::Info,
        "Triangles: 1 definition added, 8 already in the session",
    );
}

#[test]
fn another_definition_of_a_name_adds_nothing() {
    for (text, verb) in [
        ("heron := 2", "defined"),
        ("heron(x) := x", "defined"),
        ("heron(a, b, c) := a + b + c", "defined"),
        ("heron :∈ Real", "declared"),
    ] {
        let mut state = AppState::new();
        append(&mut state, "x");
        append(&mut state, text);
        let before = state.session.clone();
        load(&mut state, "triangles");
        assert_eq!(state.session, before, "{text}");
        assert_eq!(state.highlight, None, "{text}");
        let expected = format!("Triangles: heron is already {verb} in #2; delete that entry first");
        message(&state, MessageKind::Error, &expected);
    }
}

#[test]
fn a_declaration_is_skipped_or_clashes() {
    let source = r#"
[library]
format = 1
id = "waves"
area = "Physics"
title = "Waves"
description = "A declaration."

[[library.entries]]
entry = "s :∈ Real (0, inf)"
doc = "A variable."
"#;
    let library = Library::decode(&[source]).expect("decodes");
    let topic = library.topic("waves").expect("the topic");

    let mut state = AppState::new();
    let loaded = library::load(&mut state, topic).expect("loads");
    assert_eq!(loaded.added.len(), 1);
    assert!(loaded.present.is_empty());
    let loaded = library::load(&mut state, topic).expect("loads");
    assert!(loaded.added.is_empty());
    assert_eq!(loaded.present.len(), 1);

    for (text, verb) in [("s :∈ Complex", "declared"), ("s := 2", "defined")] {
        let mut state = AppState::new();
        append(&mut state, text);
        let before = state.session.clone();
        let error = library::load(&mut state, topic).expect_err("a clash");
        assert_eq!(
            error,
            format!("Waves: s is already {verb} in #1; delete that entry first")
        );
        assert_eq!(state.session, before);
    }
}

#[test]
fn a_load_reports_the_entry_of_each_definition() {
    let topic = triangles();
    let mut state = AppState::new();
    let loaded = library::load(&mut state, &topic).expect("loads");
    assert_eq!(loaded.added.len(), 9);
    for (id, item) in loaded.added {
        let Item::Entry { expr, .. } = item else {
            panic!("a definition expected");
        };
        assert_eq!(state.session.get(id).and_then(|e| e.expr()), Some(expr));
    }
}

#[test]
fn an_unknown_topic_is_an_error() {
    let mut state = AppState::new();
    load(&mut state, "nothing");
    assert!(state.session.entries().is_empty());
    message(&state, MessageKind::Error, "unknown library topic nothing");
}

#[test]
fn a_topic_loads_while_a_job_runs() {
    let mut state = AppState::new();
    append(&mut state, "x + x");
    state.highlight = Some(state.session.entries()[0].id);
    let registry = registry();
    update(
        &mut state,
        &registry,
        Action::Run(CommandId::new("algebra.simplify")),
    );
    let effects = update(
        &mut state,
        &registry,
        Action::Run(CommandId::new("form.submit")),
    );
    let _ = job(&effects);
    load(&mut state, "triangles");
    assert_eq!(
        state.session.entries().len(),
        1 + all_of(&triangles()).len()
    );
    assert!(state.busy());
}

#[test]
fn a_load_from_select_goes_back_home() {
    let mut state = AppState::new();
    append(&mut state, "x + y");
    state.highlight = Some(state.session.entries()[0].id);
    update(
        &mut state,
        &registry(),
        Action::Run(CommandId::new("select.start")),
    );
    assert_eq!(state.mode, Mode::Select);
    load(&mut state, "triangles");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
}

#[test]
fn the_settings_do_not_change_what_is_loaded() {
    let mut state = AppState::new();
    let mut settings = state.session.settings().clone();
    settings.input_mode = InputMode::Word;
    settings.radix_in = 16;
    state.session.set_settings(settings);
    load(&mut state, "triangles");
    assert_eq!(texts(&state), all_of(&triangles()));
}

#[test]
fn every_topic_fits_in_one_session_that_survives_its_file() {
    let library = Library::embedded().expect("the embedded catalog decodes");
    let mut state = AppState::new();
    for topic in library.topics() {
        library::load(&mut state, topic).unwrap_or_else(|error| panic!("{error}"));
    }
    let json = state.session.to_json().expect("serializes");
    let read = Session::from_json(&json).expect("reads back");
    assert_eq!(read.entries(), state.session.entries());
}
