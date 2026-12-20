//! Following a comment's links: Enter follows the focused link of a highlighted comment (and
//! still starts selecting inside an expression), Tab and Shift+Tab move the link focus, and a
//! click on a link follows it.

use acas_commands::{Action, AppState, CommandId, Mode, Registry, update};
use acas_expr::parser::{ParseContext, parse};
use acas_session::{EntryId, Provenance};

fn run(state: &mut AppState, id: &str) {
    let effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
    assert!(effects.is_empty(), "{id}: {effects:?}");
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn typed(state: &mut AppState, text: &str) -> EntryId {
    let expr = parse(text, &ParseContext::default()).expect("parses");
    let id = state
        .session
        .append(expr, Some(text.to_string()), Provenance::Authored);
    state.highlight = Some(id);
    id
}

/// The expressions `x` (#1) and `y` (#2) and the comment `stored` (#3), highlighted; returns
/// the ids of #1 and #2.
fn with_comment(stored: impl Fn(EntryId, EntryId) -> String) -> (AppState, EntryId, EntryId) {
    let mut state = AppState::new();
    let first = typed(&mut state, "x");
    let second = typed(&mut state, "y");
    let note = state.session.append_comment(stored(first, second));
    state.highlight = Some(note);
    (state, first, second)
}

fn two_links() -> (AppState, EntryId, EntryId) {
    with_comment(|a, b| format!("see #{{{}}} and #{{{}}}", a.0, b.0))
}

#[test]
fn enter_on_an_expression_still_selects_inside_it() {
    let mut state = AppState::new();
    typed(&mut state, "x + y");
    let mut expected = AppState::new();
    typed(&mut expected, "x + y");
    run(&mut expected, "select.start");
    run(&mut state, "entry.activate");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(state.mode, expected.mode);
    assert_eq!(state.selection, expected.selection);
}

#[test]
fn right_and_left_still_start_selecting_and_need_an_expression() {
    let mut state = AppState::new();
    typed(&mut state, "x + y");
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    let (mut state, _, _) = two_links();
    run(&mut state, "select.start");
    assert_eq!(status(&state), "Select part: the entry is a comment");
}

#[test]
fn enter_on_a_comment_follows_its_first_link() {
    let (mut state, first, _) = two_links();
    run(&mut state, "entry.activate");
    assert_eq!(state.highlight, Some(first));
    assert_eq!(state.highlighted_position(), Some(1));
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn tab_moves_the_focus_to_the_next_link_and_enter_follows_it() {
    let (mut state, _, second) = two_links();
    run(&mut state, "link.next");
    run(&mut state, "entry.activate");
    assert_eq!(state.highlight, Some(second));
}

#[test]
fn the_focus_does_not_wrap_around() {
    let (mut state, _, second) = two_links();
    run(&mut state, "link.next");
    run(&mut state, "link.next");
    run(&mut state, "entry.activate");
    assert_eq!(
        state.highlight,
        Some(second),
        "Tab at the last link stays put"
    );
    let (mut state, first_again, _) = two_links();
    run(&mut state, "link.prev");
    run(&mut state, "entry.activate");
    assert_eq!(
        state.highlight,
        Some(first_again),
        "Shift+Tab at the first link stays put"
    );
}

#[test]
fn shift_tab_moves_the_focus_back() {
    let (mut state, first, _) = two_links();
    run(&mut state, "link.next");
    run(&mut state, "link.prev");
    run(&mut state, "entry.activate");
    assert_eq!(state.highlight, Some(first));
}

#[test]
fn the_focus_resets_after_highlighting_another_entry_and_coming_back() {
    let (mut state, first, _) = two_links();
    let note = state.highlight.expect("the comment");
    run(&mut state, "link.next");
    run(&mut state, "nav.prev");
    assert_ne!(state.highlight, Some(note));
    run(&mut state, "nav.last");
    assert_eq!(state.highlight, Some(note));
    run(&mut state, "entry.activate");
    assert_eq!(state.highlight, Some(first), "the first link again");
}

#[test]
fn a_comment_without_links_refuses_the_three_commands() {
    let mut state = AppState::new();
    let note = state.session.append_comment("no links **here**".into());
    state.highlight = Some(note);
    for (id, name) in [
        ("entry.activate", "Open entry"),
        ("link.next", "Next link"),
        ("link.prev", "Previous link"),
    ] {
        run(&mut state, id);
        assert_eq!(
            status(&state),
            format!("{name}: the comment has no link"),
            "{id}"
        );
        assert_eq!(state.highlight, Some(note), "{id}");
    }
}

#[test]
fn the_link_commands_need_a_comment() {
    let mut state = AppState::new();
    run(&mut state, "link.next");
    assert_eq!(status(&state), "Next link: no entry highlighted");
    typed(&mut state, "x");
    run(&mut state, "link.next");
    assert_eq!(status(&state), "Next link: the entry is not a comment");
    run(&mut state, "link.prev");
    assert_eq!(status(&state), "Previous link: the entry is not a comment");
}

#[test]
fn a_deleted_target_cannot_be_followed() {
    let (mut state, first, _) = two_links();
    let note = state.highlight.expect("the comment");
    state.session.delete(first).expect("deletes");
    run(&mut state, "entry.activate");
    assert_eq!(status(&state), "Follow link: the entry was deleted");
    assert_eq!(state.highlight, Some(note));
}

#[test]
fn a_click_on_a_link_follows_it() {
    let (mut state, first, second) = two_links();
    update(&mut state, &Registry::builtin(), Action::FollowLink(second));
    assert_eq!(state.highlight, Some(second));
    assert_eq!(state.mode, Mode::Home);
    update(&mut state, &Registry::builtin(), Action::FollowLink(first));
    assert_eq!(state.highlight, Some(first));
}

#[test]
fn a_click_on_a_deleted_target_says_so() {
    let (mut state, first, _) = two_links();
    let note = state.highlight.expect("the comment");
    state.session.delete(first).expect("deletes");
    update(&mut state, &Registry::builtin(), Action::FollowLink(first));
    assert_eq!(status(&state), "Follow link: the entry was deleted");
    assert_eq!(state.highlight, Some(note));
}
