//! Editing a comment: F2 loads the highlighted comment into the author line as `"` plus its typed
//! form, and accepting replaces the comment in place.

use acas_commands::{Action, AppState, CommandId, Mode, Registry, update};
use acas_expr::parser::{ParseContext, parse};
use acas_session::{Body, EntryId, Provenance};

fn run(state: &mut AppState, id: &str) {
    let effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
    assert!(effects.is_empty(), "{id}: {effects:?}");
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

/// A state with the expression `x` as #1 and the comment `see #{1}` as #2, highlighted;
/// returns the ids of #1 and #2.
fn with_comment() -> (AppState, EntryId, EntryId) {
    let mut state = AppState::new();
    let expr = parse("x", &ParseContext::default()).expect("parses");
    let first = state
        .session
        .append(expr, Some("x".into()), Provenance::Authored);
    let note = state
        .session
        .append_comment(format!("see #{{{}}}", first.0));
    state.highlight = Some(note);
    (state, first, note)
}

/// The text of the comment `id`.
fn comment_text(state: &AppState, id: EntryId) -> String {
    match &state.session.get(id).expect("the entry").body {
        Body::Comment(text) => text.clone(),
        Body::Expr(_) => panic!("an expression"),
    }
}

/// Starts editing the highlighted comment with `line` as the author line.
fn edit_with(state: &mut AppState, line: &str) {
    run(state, "entry.edit");
    state.author = line.to_string();
}

#[test]
fn f2_loads_the_comment_with_links_as_current_positions() {
    let (mut state, first, note) = with_comment();
    run(&mut state, "entry.edit");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.author, "\"see #1");
    assert_eq!(state.editing, Some(note));
    state.session.move_to(note, 1).expect("moves");
    run(&mut state, "author.cancel");
    run(&mut state, "entry.edit");
    assert_eq!(state.author, "\"see #2", "{first:?} is now #2");
}

#[test]
fn editing_an_expression_is_refused() {
    let (mut state, first, _) = with_comment();
    state.highlight = Some(first);
    run(&mut state, "entry.edit");
    assert_eq!(status(&state), "Edit comment: the entry is not a comment");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.editing, None);
}

#[test]
fn editing_needs_a_highlighted_entry() {
    let mut state = AppState::new();
    run(&mut state, "entry.edit");
    assert_eq!(status(&state), "Edit comment: no entry highlighted");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn accepting_replaces_the_comment_in_place() {
    for command in ["author.accept", "author.accept_simplify"] {
        let (mut state, first, note) = with_comment();
        let revision = state.session.entries().len();
        edit_with(&mut state, "\"new **text** #1");
        run(&mut state, command);
        assert_eq!(
            comment_text(&state, note),
            format!("new **text** #{{{}}}", first.0),
            "{command}"
        );
        assert_eq!(state.session.entries().len(), revision, "{command}");
        assert_eq!(state.session.position_of(note), Some(2), "{command}");
        assert_eq!(state.highlight, Some(note), "{command}");
        assert_eq!(state.mode, Mode::Home, "{command}");
        assert_eq!(state.author, "", "{command}");
        assert_eq!(state.editing, None, "{command}");
    }
}

#[test]
fn an_edit_is_one_undo_step() {
    let (mut state, first, note) = with_comment();
    edit_with(&mut state, "\"changed");
    run(&mut state, "author.accept");
    assert_eq!(comment_text(&state, note), "changed");
    run(&mut state, "edit.undo");
    assert_eq!(comment_text(&state, note), format!("see #{{{}}}", first.0));
    assert_eq!(state.session.entries().len(), 2);
}

#[test]
fn esc_leaves_the_comment_unchanged_and_stops_editing() {
    let (mut state, first, note) = with_comment();
    edit_with(&mut state, "\"changed");
    run(&mut state, "author.cancel");
    assert_eq!(comment_text(&state, note), format!("see #{{{}}}", first.0));
    assert_eq!(state.editing, None);
    assert_eq!(state.author, "");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn removing_the_leading_quote_is_refused() {
    let (mut state, first, note) = with_comment();
    edit_with(&mut state, "see it");
    run(&mut state, "author.accept");
    assert_eq!(status(&state), "Edit comment: a comment starts with \"");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.author, "see it");
    assert_eq!(state.editing, Some(note));
    assert_eq!(comment_text(&state, note), format!("see #{{{}}}", first.0));
}

#[test]
fn an_empty_comment_is_refused() {
    for line in ["\"", "\"   "] {
        let (mut state, first, note) = with_comment();
        edit_with(&mut state, line);
        run(&mut state, "author.accept");
        assert_eq!(
            status(&state),
            "Edit comment: the comment is empty",
            "{line:?}"
        );
        assert_eq!(state.mode, Mode::Author, "{line:?}");
        assert_eq!(state.author, line, "{line:?}");
        assert_eq!(state.editing, Some(note), "{line:?}");
        assert_eq!(comment_text(&state, note), format!("see #{{{}}}", first.0));
    }
}

#[test]
fn a_link_to_a_missing_entry_is_refused() {
    let (mut state, first, note) = with_comment();
    edit_with(&mut state, "\"see #9");
    run(&mut state, "author.accept");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.author, "\"see #9");
    assert_eq!(state.editing, Some(note));
    assert_eq!(comment_text(&state, note), format!("see #{{{}}}", first.0));
}

#[test]
fn an_append_after_an_edit_is_an_ordinary_append() {
    let (mut state, _, _) = with_comment();
    edit_with(&mut state, "\"changed");
    run(&mut state, "author.accept");
    state.mode = Mode::Author;
    state.author = "x + 1".into();
    run(&mut state, "author.accept");
    assert_eq!(state.session.entries().len(), 3);
    assert!(matches!(state.session.entries()[2].body, Body::Expr(_)));
    state.mode = Mode::Author;
    state.author = "\"another".into();
    run(&mut state, "author.accept");
    assert_eq!(state.session.entries().len(), 4);
    assert_eq!(
        comment_text(&state, state.session.entries()[3].id),
        "another"
    );
}

#[test]
fn an_append_after_cancelling_an_edit_is_an_ordinary_append() {
    let (mut state, _, note) = with_comment();
    edit_with(&mut state, "\"changed");
    run(&mut state, "author.cancel");
    state.mode = Mode::Author;
    state.author = "\"another".into();
    run(&mut state, "author.accept");
    assert_eq!(state.session.entries().len(), 3);
    assert_ne!(comment_text(&state, note), "another");
}

#[test]
fn deleting_the_comment_while_editing_is_an_error_that_leaves_the_author_line() {
    let (mut state, _, note) = with_comment();
    edit_with(&mut state, "\"changed");
    state.session.delete(note).expect("deletes");
    run(&mut state, "author.accept");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.editing, None);
    assert_eq!(state.session.entries().len(), 1);
    assert!(
        status(&state).starts_with("Edit comment:"),
        "{}",
        status(&state)
    );
}
