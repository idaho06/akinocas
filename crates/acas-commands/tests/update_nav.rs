//! `update()` for the author line, navigation, delete, undo and refusals. Each test: state S
//! + action A ⇒ state S′ and effects [E].

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, update};
use acas_expr::parser::{ParseContext, parse};
use acas_session::Provenance;

/// Runs the command `id`, which must have no effects. A math command opens its form, which is
/// submitted at once with its defaults, as `X Enter` would.
fn run(state: &mut AppState, id: &str) {
    let mut effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
    if state.mode == Mode::Form && !id.starts_with("form.") {
        effects = update(
            state,
            &Registry::builtin(),
            Action::Run(CommandId::new("form.submit")),
        );
    }
    assert!(effects.is_empty(), "{id}: {effects:?}");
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

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

// ---------------------------------------------------------------- the author line

#[test]
fn a_new_state_is_empty_in_home() {
    let state = AppState::new();
    assert_eq!(state.mode, Mode::Home);
    assert!(state.session.entries().is_empty());
    assert_eq!(state.highlight, None);
    assert_eq!(status(&state), "");
}

#[test]
fn author_start_enters_author_mode() {
    let mut state = AppState::new();
    run(&mut state, "author.start");
    assert_eq!(state.mode, Mode::Author);
}

#[test]
fn accept_appends_highlights_clears_and_returns_home() {
    let mut state = AppState::new();
    run(&mut state, "author.start");
    state.author = "x^2 + 1".into();
    run(&mut state, "author.accept");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.author, "");
    assert_eq!(state.session.entries().len(), 1);
    let entry = &state.session.entries()[0];
    assert_eq!(entry.input.as_deref(), Some("x^2 + 1"));
    assert_eq!(entry.provenance, Provenance::Authored);
    assert_eq!(state.highlight, Some(entry.id));
    assert_eq!(state.highlighted_position(), Some(1));
    assert_eq!(status(&state), "typed");
}

#[test]
fn accept_parses_with_the_session_s_references() {
    let mut state = with_entries(&["x + 1"]);
    state.mode = Mode::Author;
    state.author = "#1^2".into();
    run(&mut state, "author.accept");
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(state.highlighted_position(), Some(2));
}

#[test]
fn a_line_that_does_not_parse_stays_in_author_mode() {
    let mut state = AppState::new();
    state.mode = Mode::Author;
    state.author = "2 +".into();
    run(&mut state, "author.accept");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.author, "2 +");
    assert!(state.session.entries().is_empty());
}

#[test]
fn a_blank_line_returns_home_and_adds_nothing() {
    let mut state = AppState::new();
    state.mode = Mode::Author;
    state.author = "   ".into();
    run(&mut state, "author.accept");
    assert_eq!(state.mode, Mode::Home);
    assert!(state.session.entries().is_empty());
}

#[test]
fn cancel_clears_the_line_and_returns_home() {
    let mut state = AppState::new();
    state.mode = Mode::Author;
    state.author = "x + ".into();
    run(&mut state, "author.cancel");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.author, "");
}

// ---- Author mode entered from Select: the selection is kept -----------------------

/// Runs the command `id` and returns its effects.
fn run_effects(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

/// A state with `x + y` as the highlighted entry, in Select mode with its first operand (`x`)
/// selected.
fn in_select_with_part() -> AppState {
    let mut state = with_entries(&["x + y"]);
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    assert!(state.selection.is_some());
    state
}

#[test]
fn author_start_from_select_keeps_the_selection() {
    let mut state = in_select_with_part();
    let selection = state.selection.clone();
    run(&mut state, "author.start");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.selection, selection);
}

#[test]
fn f3_in_that_author_mode_pastes_the_selected_part() {
    let mut state = in_select_with_part();
    run(&mut state, "author.start");
    let effects = run_effects(&mut state, "author.insert_entry");
    assert_eq!(effects, [Effect::InsertText("x".to_string())]);
    assert_eq!(state.mode, Mode::Author, "the mode does not change");
    assert!(state.selection.is_some(), "the selection is kept");
    // F3 again re-pastes the same part.
    let effects = run_effects(&mut state, "author.insert_entry");
    assert_eq!(effects, [Effect::InsertText("x".to_string())]);
}

#[test]
fn f4_pastes_the_selected_part_in_parentheses() {
    let mut state = in_select_with_part();
    run(&mut state, "author.start");
    let effects = run_effects(&mut state, "author.insert_entry_paren");
    assert_eq!(effects, [Effect::InsertText("(x)".to_string())]);
    assert_eq!(state.mode, Mode::Author);
}

#[test]
fn esc_in_that_author_mode_returns_to_select_with_the_selection() {
    let mut state = in_select_with_part();
    let selection = state.selection.clone();
    run(&mut state, "author.start");
    state.author = "z".into();
    run(&mut state, "author.cancel");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(state.selection, selection);
    assert_eq!(state.author, "");
}

#[test]
fn accept_in_that_author_mode_returns_home_and_clears_the_selection() {
    let mut state = in_select_with_part();
    run(&mut state, "author.start");
    state.author = "z".into();
    run(&mut state, "author.accept");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    assert_eq!(state.session.entries().len(), 2);
}

#[test]
fn a_blank_accept_in_that_author_mode_also_clears_the_selection() {
    let mut state = in_select_with_part();
    run(&mut state, "author.start");
    run(&mut state, "author.accept");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    assert_eq!(state.session.entries().len(), 1);
}

// ---------------------------------------------------------------- navigation

#[test]
fn navigation_moves_the_highlight_by_position_and_stops_at_the_ends() {
    let mut state = with_entries(&["1", "2", "3"]);
    run(&mut state, "nav.prev");
    assert_eq!(state.highlighted_position(), Some(2));
    run(&mut state, "nav.first");
    assert_eq!(state.highlighted_position(), Some(1));
    run(&mut state, "nav.prev");
    assert_eq!(state.highlighted_position(), Some(1));
    run(&mut state, "nav.next");
    assert_eq!(state.highlighted_position(), Some(2));
    run(&mut state, "nav.last");
    assert_eq!(state.highlighted_position(), Some(3));
    run(&mut state, "nav.next");
    assert_eq!(state.highlighted_position(), Some(3));
}

#[test]
fn with_no_highlight_navigation_starts_from_the_last_entry() {
    let mut state = with_entries(&["1", "2", "3"]);
    state.highlight = None;
    run(&mut state, "nav.prev");
    assert_eq!(state.highlighted_position(), Some(2));
}

#[test]
fn with_no_entries_navigation_highlights_nothing() {
    let mut state = AppState::new();
    run(&mut state, "nav.next");
    assert_eq!(state.highlight, None);
}

// ---------------------------------------------------------------- delete, undo, redo

#[test]
fn delete_highlights_the_entry_now_at_its_position() {
    let mut state = with_entries(&["1", "2", "3"]);
    run(&mut state, "nav.first");
    let second = state.session.entries()[1].id;
    run(&mut state, "entry.delete");
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(state.highlight, Some(second));
}

#[test]
fn deleting_the_last_entry_highlights_the_new_last_one() {
    let mut state = with_entries(&["1", "2"]);
    let first = state.session.entries()[0].id;
    run(&mut state, "entry.delete");
    assert_eq!(state.highlight, Some(first));
    run(&mut state, "entry.delete");
    assert_eq!(state.highlight, None);
}

#[test]
fn undo_and_redo_restore_the_entries() {
    let mut state = with_entries(&["1", "2"]);
    run(&mut state, "entry.delete");
    run(&mut state, "edit.undo");
    assert_eq!(state.session.entries().len(), 2);
    run(&mut state, "edit.redo");
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn undo_moves_a_highlight_whose_entry_is_gone_to_the_last_entry() {
    let mut state = with_entries(&["1", "2"]);
    run(&mut state, "edit.undo");
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.highlighted_position(), Some(1));
}

#[test]
fn nothing_to_undo_or_redo_says_so() {
    let mut state = AppState::new();
    run(&mut state, "edit.undo");
    assert_eq!(status(&state), "Nothing to undo");
    run(&mut state, "edit.redo");
    assert_eq!(status(&state), "Nothing to redo");
}

// ---------------------------------------------------------------- refusals and messages

#[test]
fn a_command_without_a_highlighted_entry_is_refused() {
    let mut state = AppState::new();
    run(&mut state, "entry.delete");
    assert_eq!(status(&state), "Delete entry: no entry highlighted");
}

#[test]
fn a_command_that_needs_an_expression_refuses_a_comment() {
    let mut state = AppState::new();
    let id = state.session.append_comment("a note".into());
    state.highlight = Some(id);
    run(&mut state, "algebra.simplify");
    assert_eq!(status(&state), "Simplify: the entry is a comment");
}

#[test]
fn check_refuses_an_expression_that_is_not_a_relation() {
    let mut state = with_entries(&["x + 1"]);
    run(&mut state, "algebra.check");
    assert_eq!(status(&state), "Check: not a relation");
}

#[test]
fn check_applies_to_a_condition() {
    for input in ["x > 0 and y > 0", "x > 0 or y > 0", "0 < x < 3"] {
        let mut state = with_entries(&[input]);
        // The command starts an engine job, so it does not go through `run`.
        update(
            &mut state,
            &Registry::builtin(),
            Action::Run(CommandId::new("algebra.check")),
        );
        assert_ne!(status(&state), "Check: not a relation", "{input}");
    }
}

#[test]
fn an_unknown_command_says_so() {
    let mut state = AppState::new();
    run(&mut state, "no.such");
    assert_eq!(status(&state), "unknown command no.such");
}

#[test]
fn the_message_lasts_until_the_next_command() {
    let mut state = with_entries(&["1"]);
    run(&mut state, "no.such");
    assert_ne!(status(&state), "typed");
    run(&mut state, "nav.first");
    assert_eq!(status(&state), "typed");
}

// ---------------------------------------------------------------- a click on an entry

fn click(state: &mut AppState, n: usize) {
    let effects = update(state, &Registry::builtin(), Action::Highlight(n));
    assert!(effects.is_empty(), "{effects:?}");
}

#[test]
fn a_click_highlights_the_entry() {
    let mut state = with_entries(&["1", "2", "3"]);
    click(&mut state, 1);
    assert_eq!(state.highlighted_position(), Some(1));
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn a_click_from_select_or_plot_goes_home() {
    let mut state = with_entries(&["x + 1", "2"]);
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    click(&mut state, 1);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    assert_eq!(state.highlighted_position(), Some(1));

    state.mode = Mode::Plot;
    click(&mut state, 2);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.highlighted_position(), Some(2));
}

#[test]
fn a_click_is_ignored_in_the_other_modes_and_past_the_last_entry() {
    let mut state = with_entries(&["1", "2"]);
    for mode in [
        Mode::Author,
        Mode::Form,
        Mode::Menu,
        Mode::Palette,
        Mode::Help,
    ] {
        state.mode = mode;
        click(&mut state, 1);
        assert_eq!(state.highlighted_position(), Some(2), "{mode:?}");
        assert_eq!(state.mode, mode);
    }
    state.mode = Mode::Home;
    click(&mut state, 9);
    assert_eq!(state.highlighted_position(), Some(2));
}
