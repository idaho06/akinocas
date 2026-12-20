//! `update()` for moving the highlighted entry up and down. Each test: state S + action A ⇒
//! state S′.

use acas_commands::{Action, AppState, CommandId, Mode, Registry, update};
use acas_expr::parser::{ParseContext, parse};
use acas_session::Provenance;

/// Runs the command `id`, which must have no effects.
fn run(state: &mut AppState, id: &str) {
    let effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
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

/// The entries' ids in order.
fn order(state: &AppState) -> Vec<u64> {
    state.session.entries().iter().map(|e| e.id.0).collect()
}

#[test]
fn moving_up_swaps_with_the_previous_entry_and_keeps_the_highlight() {
    let mut state = with_entries(&["a", "b", "c"]);
    let before = order(&state);
    run(&mut state, "entry.move_up");
    assert_eq!(order(&state), [before[0], before[2], before[1]]);
    assert_eq!(state.highlighted_position(), Some(2));
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(status(&state), "");
}

#[test]
fn moving_down_swaps_with_the_next_entry_and_keeps_the_highlight() {
    let mut state = with_entries(&["a", "b", "c"]);
    let before = order(&state);
    run(&mut state, "nav.first");
    run(&mut state, "entry.move_down");
    assert_eq!(order(&state), [before[1], before[0], before[2]]);
    assert_eq!(state.highlighted_position(), Some(2));
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(status(&state), "");
}

#[test]
fn each_move_is_one_undo_step() {
    let mut state = with_entries(&["a", "b", "c"]);
    let before = order(&state);
    run(&mut state, "entry.move_up");
    run(&mut state, "entry.move_up");
    assert_eq!(order(&state), [before[2], before[0], before[1]]);
    run(&mut state, "edit.undo");
    assert_eq!(order(&state), [before[0], before[2], before[1]]);
    run(&mut state, "edit.undo");
    assert_eq!(order(&state), before);
}

#[test]
fn the_first_entry_cannot_move_up() {
    let mut state = with_entries(&["a", "b"]);
    run(&mut state, "nav.first");
    let before = order(&state);
    let revision = state.session.entries_revision();
    run(&mut state, "entry.move_up");
    assert_eq!(status(&state), "Move entry up: already the first entry");
    assert_eq!(order(&state), before);
    assert_eq!(state.session.entries_revision(), revision);
    assert_eq!(state.highlighted_position(), Some(1));
}

#[test]
fn the_last_entry_cannot_move_down() {
    let mut state = with_entries(&["a", "b"]);
    let before = order(&state);
    let revision = state.session.entries_revision();
    run(&mut state, "entry.move_down");
    assert_eq!(status(&state), "Move entry down: already the last entry");
    assert_eq!(order(&state), before);
    assert_eq!(state.session.entries_revision(), revision);
    assert_eq!(state.highlighted_position(), Some(2));
}

#[test]
fn a_single_entry_cannot_move_either_way() {
    let mut state = with_entries(&["a"]);
    run(&mut state, "entry.move_up");
    assert_eq!(status(&state), "Move entry up: already the first entry");
    run(&mut state, "entry.move_down");
    assert_eq!(status(&state), "Move entry down: already the last entry");
}

#[test]
fn moving_needs_a_highlighted_entry() {
    let mut state = AppState::new();
    run(&mut state, "entry.move_up");
    assert_eq!(status(&state), "Move entry up: no entry highlighted");
    run(&mut state, "entry.move_down");
    assert_eq!(status(&state), "Move entry down: no entry highlighted");
}

#[test]
fn a_comment_moves_like_an_expression() {
    let mut state = with_entries(&["a", "b"]);
    let note = state.session.append_comment("a note".into());
    state.highlight = Some(note);
    let before = order(&state);
    run(&mut state, "entry.move_up");
    assert_eq!(order(&state), [before[0], before[2], before[1]]);
    assert_eq!(state.highlighted_position(), Some(2));
    run(&mut state, "entry.move_up");
    assert_eq!(order(&state), [before[2], before[0], before[1]]);
    assert_eq!(state.highlighted_position(), Some(1));
    assert_eq!(state.highlight, Some(note));
}
