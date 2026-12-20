//! Typing a comment: a leading `"` in the author line makes a comment instead of an expression,
//! for Enter and Ctrl+Enter, while a job runs or not.

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, update};
use acas_expr::parser::{ParseContext, parse};
use acas_session::{Body, Provenance};

/// Runs the command `id` and returns its effects. A math command opens its form, which is
/// submitted at once with its defaults, as `X Enter` would.
fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    let effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
    if state.mode == Mode::Form && !id.starts_with("form.") {
        return update(
            state,
            &Registry::builtin(),
            Action::Run(CommandId::new("form.submit")),
        );
    }
    effects
}

/// A state with `texts` authored as entries #1, #2, …, the last one highlighted.
fn with_entries(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &ParseContext::default()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

/// Types `line` in the author line and runs `command` (`author.accept` or
/// `author.accept_simplify`).
fn type_line(state: &mut AppState, line: &str, command: &str) -> Vec<Effect> {
    state.mode = Mode::Author;
    state.author = line.to_string();
    run(state, command)
}

/// The text of the last entry, which must be a comment.
fn last_comment(state: &AppState) -> String {
    match &state.session.entries().last().expect("an entry").body {
        Body::Comment(text) => text.clone(),
        Body::Expr(_) => panic!("the last entry is an expression"),
    }
}

#[test]
fn a_leading_quote_appends_a_comment_highlights_it_and_returns_home() {
    for command in ["author.accept", "author.accept_simplify"] {
        let mut state = AppState::new();
        let effects = type_line(&mut state, "\"Note **x**", command);
        assert!(effects.is_empty(), "{command}: {effects:?}");
        assert_eq!(state.session.entries().len(), 1, "{command}");
        assert_eq!(last_comment(&state), "Note **x**", "{command}");
        assert_eq!(state.mode, Mode::Home, "{command}");
        assert_eq!(state.author, "", "{command}");
        assert_eq!(state.highlighted_position(), Some(1), "{command}");
        assert!(!state.busy(), "{command}");
    }
}

#[test]
fn the_closing_quote_is_optional_and_a_trailing_equals_is_text() {
    let mut state = AppState::new();
    type_line(&mut state, "\"hello\"", "author.accept");
    assert_eq!(last_comment(&state), "hello");
    let effects = type_line(&mut state, "\"a =", "author.accept");
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(last_comment(&state), "a =");
}

#[test]
fn a_typed_position_is_stored_as_the_entry_id() {
    let mut state = with_entries(&["x + 1", "y"]);
    let first = state.session.by_position(1).expect("#1").id;
    type_line(&mut state, "\"see #1", "author.accept");
    assert_eq!(last_comment(&state), format!("see #{{{}}}", first.0));
    assert_eq!(state.session.entries().len(), 3);
    assert_eq!(state.highlighted_position(), Some(3));
}

#[test]
fn a_link_to_a_missing_entry_keeps_the_line_in_author_mode() {
    for command in ["author.accept", "author.accept_simplify"] {
        let mut state = with_entries(&["x"]);
        type_line(&mut state, "\"see #9", command);
        assert_eq!(state.mode, Mode::Author, "{command}");
        assert_eq!(state.author, "\"see #9", "{command}");
        assert_eq!(state.session.entries().len(), 1, "{command}");
    }
}

#[test]
fn an_empty_comment_goes_back_to_home_and_adds_nothing() {
    for command in ["author.accept", "author.accept_simplify"] {
        for line in ["\"", "\"   "] {
            let mut state = AppState::new();
            type_line(&mut state, line, command);
            assert_eq!(state.mode, Mode::Home, "{command}: {line:?}");
            assert!(state.session.entries().is_empty(), "{command}: {line:?}");
        }
    }
}

#[test]
fn an_expression_line_is_still_an_expression() {
    let mut state = AppState::new();
    type_line(&mut state, "x + 1", "author.accept");
    assert!(matches!(state.session.entries()[0].body, Body::Expr(_)));
}

#[test]
fn a_comment_is_one_undo_step() {
    let mut state = with_entries(&["x"]);
    type_line(&mut state, "\"note", "author.accept");
    assert_eq!(state.session.entries().len(), 2);
    run(&mut state, "edit.undo");
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn a_comment_is_accepted_while_a_job_runs() {
    for command in ["author.accept", "author.accept_simplify"] {
        let mut state = with_entries(&["x + x"]);
        let effects = run(&mut state, "algebra.simplify");
        assert!(!effects.is_empty(), "the job starts");
        assert!(state.busy());
        let effects = type_line(&mut state, "\"while busy", command);
        assert!(effects.is_empty(), "{command}: {effects:?}");
        assert_eq!(last_comment(&state), "while busy", "{command}");
        assert_eq!(state.mode, Mode::Home, "{command}");
        assert!(state.busy(), "{command}: the job still runs");
    }
}
