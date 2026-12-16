//! The app's own state changes go through `update()`:
//! `Action::Notice` for the runtime's status messages, `Action::AuthorEdit` for the author
//! line's text field and its F3/F4 insert, as `Action::PaletteEdit` is for the palette.

use acas_commands::{Action, AppState, CommandId, MessageKind, Mode, Registry, update};

fn act(state: &mut AppState, action: Action) {
    let effects = update(state, &Registry::builtin(), action);
    assert!(effects.is_empty(), "{effects:?}");
}

fn message(state: &AppState) -> Option<(MessageKind, String)> {
    state
        .message
        .as_ref()
        .map(|m| (m.kind.clone(), m.text.clone()))
}

#[test]
fn a_notice_sets_the_message() {
    let mut state = AppState::new();
    act(
        &mut state,
        Action::Notice(MessageKind::Error, "recent files: disk full".into()),
    );
    assert_eq!(
        message(&state),
        Some((MessageKind::Error, "recent files: disk full".into()))
    );
    act(
        &mut state,
        Action::Notice(MessageKind::Info, "Copied the plot".into()),
    );
    assert_eq!(
        message(&state),
        Some((MessageKind::Info, "Copied the plot".into()))
    );
}

#[test]
fn a_warning_notice_sets_a_warning_message() {
    let mut state = AppState::new();
    act(
        &mut state,
        Action::Notice(MessageKind::Warning, "careful".into()),
    );
    assert_eq!(
        message(&state),
        Some((MessageKind::Warning, "careful".into()))
    );
}

#[test]
fn a_notice_changes_nothing_else() {
    let mut state = AppState::new();
    state.mode = Mode::Plot;
    let revision = state.session.revision();
    act(&mut state, Action::Notice(MessageKind::Info, "hi".into()));
    assert_eq!(state.mode, Mode::Plot);
    assert_eq!(state.session.revision(), revision);
    assert!(!state.session.can_undo());
}

#[test]
fn an_author_edit_sets_the_author_text_in_author_mode() {
    let mut state = AppState::new();
    act(&mut state, Action::Run(CommandId::new("author.start")));
    assert_eq!(state.mode, Mode::Author);
    act(&mut state, Action::AuthorEdit("x^2 + 1".into()));
    assert_eq!(state.author, "x^2 + 1");
    act(&mut state, Action::AuthorEdit(String::new()));
    assert_eq!(state.author, "");
}

#[test]
fn an_author_edit_outside_author_mode_does_nothing() {
    let mut state = AppState::new();
    state.author = "kept".into();
    act(&mut state, Action::AuthorEdit("x".into()));
    assert_eq!(state.author, "kept");
    assert_eq!(state.mode, Mode::Home);
}
