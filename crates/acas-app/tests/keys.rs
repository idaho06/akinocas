//! The Phase 2 keyboard layer (P2.8a; ADR 0017; spike S5 #1–#4, #9), on synthetic egui events.
//! A real key press arrives as `Key` down, `Text`, `Key` up (the order egui-winit sends), and the
//! text may come one frame later.

use acas_app::keys::{Chord, KeyCommand, KeyLayer, Mode, chord, is_modifier_key};
use eframe::egui::{Event, Key, Modifiers};

fn key(key: Key, pressed: bool, modifiers: Modifiers, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat,
        modifiers,
    }
}

fn down(k: Key) -> Event {
    key(k, true, Modifiers::NONE, false)
}

fn up(k: Key) -> Event {
    key(k, false, Modifiers::NONE, false)
}

fn text(s: &str) -> Event {
    Event::Text(s.into())
}

/// A letter as typed: key down, its text, key up.
fn letter(k: Key, c: &str) -> Vec<Event> {
    vec![down(k), text(c), up(k)]
}

fn with(k: Key, modifiers: Modifiers, c: Option<&str>) -> Vec<Event> {
    let mut events = vec![key(k, true, modifiers, false)];
    events.extend(c.map(text));
    events.push(key(k, false, modifiers, false));
    events
}

fn author_layer() -> KeyLayer {
    let mut layer = KeyLayer::new();
    layer.process(letter(Key::A, "a"));
    assert_eq!(layer.mode(), Mode::Author);
    layer
}

fn texts(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

// ---- chords -------------------------------------------------------------------------------------

#[test]
fn chords_match_modifiers_exactly() {
    let ctrl_alt = Modifiers {
        alt: true,
        ctrl: true,
        ..Modifiers::NONE
    };
    assert_eq!(chord(Modifiers::NONE), Chord::Plain);
    assert_eq!(
        chord(Modifiers::SHIFT),
        Chord::Plain,
        "Shift alone is plain"
    );
    assert_eq!(chord(Modifiers::CTRL), Chord::Ctrl);
    assert_eq!(chord(Modifiers::COMMAND), Chord::Ctrl);
    assert_eq!(chord(Modifiers::ALT), Chord::Alt);
    assert_eq!(chord(Modifiers::ALT | Modifiers::SHIFT), Chord::Alt);
    assert_eq!(chord(ctrl_alt), Chord::CtrlAlt);
}

#[test]
fn modifier_keys_are_recognised() {
    for k in [
        Key::ShiftLeft,
        Key::ShiftRight,
        Key::ControlLeft,
        Key::ControlRight,
        Key::AltLeft,
        Key::AltRight,
        Key::SuperLeft,
        Key::SuperRight,
    ] {
        assert!(is_modifier_key(k), "{k:?}");
    }
    for k in [Key::A, Key::Enter, Key::F10, Key::ArrowUp] {
        assert!(!is_modifier_key(k), "{k:?}");
    }
}

// ---- Home ---------------------------------------------------------------------------------------

#[test]
fn starts_in_home() {
    assert_eq!(KeyLayer::new().mode(), Mode::Home);
}

#[test]
fn s_in_home_simplifies_and_upper_case_too() {
    let mut layer = KeyLayer::new();
    assert_eq!(
        layer.process(letter(Key::S, "s")).commands,
        [KeyCommand::Simplify]
    );
    let shifted = with(Key::S, Modifiers::SHIFT, Some("S"));
    assert_eq!(layer.process(shifted).commands, [KeyCommand::Simplify]);
    assert_eq!(layer.mode(), Mode::Home);
}

#[test]
fn alt_s_and_ctrl_alt_s_are_not_s() {
    let mut layer = KeyLayer::new();
    assert!(
        layer
            .process(with(Key::S, Modifiers::ALT, None))
            .commands
            .is_empty()
    );
    let altgr = Modifiers {
        alt: true,
        ctrl: true,
        ..Modifiers::NONE
    };
    assert!(
        layer
            .process(with(Key::S, altgr, Some("ś")))
            .commands
            .is_empty()
    );
    assert!(
        layer
            .process(with(Key::S, Modifiers::CTRL, None))
            .commands
            .is_empty()
    );
}

#[test]
fn arrows_home_and_end_navigate() {
    let mut layer = KeyLayer::new();
    let mut events = Vec::new();
    for k in [Key::ArrowUp, Key::ArrowDown, Key::Home, Key::End] {
        events.extend([down(k), up(k)]);
    }
    assert_eq!(
        layer.process(events).commands,
        [
            KeyCommand::NavPrev,
            KeyCommand::NavNext,
            KeyCommand::NavFirst,
            KeyCommand::NavLast
        ]
    );
}

#[test]
fn a_repeated_command_key_runs_once_but_navigation_repeats() {
    let mut layer = KeyLayer::new();
    let held_s = vec![
        down(Key::S),
        text("s"),
        key(Key::S, true, Modifiers::NONE, true),
        text("s"),
        key(Key::S, true, Modifiers::NONE, true),
        text("s"),
        up(Key::S),
    ];
    assert_eq!(layer.process(held_s).commands, [KeyCommand::Simplify]);
    let held_down = vec![
        down(Key::ArrowDown),
        key(Key::ArrowDown, true, Modifiers::NONE, true),
        key(Key::ArrowDown, true, Modifiers::NONE, true),
        up(Key::ArrowDown),
    ];
    assert_eq!(layer.process(held_down).commands, [KeyCommand::NavNext; 3]);
}

#[test]
fn home_lets_no_plain_key_or_text_through() {
    let mut layer = KeyLayer::new();
    let mut events = letter(Key::X, "x");
    events.extend(letter(Key::S, "s"));
    events.push(text("?"));
    assert!(layer.process(events).kept.is_empty());
}

#[test]
fn home_passes_unbound_ctrl_and_alt_chords_and_other_events_on() {
    let mut layer = KeyLayer::new();
    let ctrl_q = with(Key::Q, Modifiers::CTRL, None);
    let out = layer.process(ctrl_q.clone());
    assert_eq!(out.kept, ctrl_q);
    let focus = Event::WindowFocused(true);
    assert_eq!(layer.process(vec![focus.clone()]).kept, [focus]);
}

// ---- entering and leaving the author line -------------------------------------------------------

#[test]
fn a_enters_the_author_line_without_typing_a() {
    let mut layer = KeyLayer::new();
    let out = layer.process(letter(Key::A, "a"));
    assert_eq!(out.commands, [KeyCommand::AuthorStart]);
    assert_eq!(layer.mode(), Mode::Author);
    assert!(
        texts(&out.kept).is_empty(),
        "the `a` is swallowed: {:?}",
        out.kept
    );
}

#[test]
fn the_text_of_a_handled_key_is_swallowed_one_frame_later_too() {
    let mut layer = KeyLayer::new();
    layer.process(vec![down(Key::A)]);
    assert_eq!(layer.mode(), Mode::Author);
    let out = layer.process(vec![text("a"), up(Key::A)]);
    assert!(texts(&out.kept).is_empty(), "{:?}", out.kept);
}

#[test]
fn only_the_first_text_is_swallowed() {
    let mut layer = KeyLayer::new();
    let mut events = letter(Key::A, "a");
    events.extend(letter(Key::X, "x"));
    events.extend(letter(Key::Y, "y"));
    let out = layer.process(events);
    assert_eq!(texts(&out.kept), ["x", "y"]);
}

#[test]
fn another_key_press_cancels_the_swallow() {
    let mut layer = KeyLayer::new();
    let out = layer.process(vec![down(Key::A), down(Key::B), text("b")]);
    assert_eq!(texts(&out.kept), ["b"], "the text belongs to B");
}

#[test]
fn a_modifier_key_press_does_not_cancel_the_swallow() {
    let mut layer = KeyLayer::new();
    let out = layer.process(vec![down(Key::A), down(Key::ShiftLeft), text("a")]);
    assert!(texts(&out.kept).is_empty(), "{:?}", out.kept);
}

#[test]
fn an_unhandled_key_swallows_nothing() {
    let mut layer = author_layer();
    let out = layer.process(letter(Key::X, "x"));
    assert_eq!(texts(&out.kept), ["x"]);
}

// ---- Author -------------------------------------------------------------------------------------

#[test]
fn letters_in_the_author_line_are_text_not_commands() {
    let mut layer = author_layer();
    let mut events = letter(Key::S, "s");
    events.extend(letter(Key::A, "a"));
    let out = layer.process(events.clone());
    assert!(out.commands.is_empty());
    assert_eq!(out.kept, events, "everything goes to the text field");
    assert_eq!(layer.mode(), Mode::Author);
}

#[test]
fn enter_accepts_and_returns_home() {
    let mut layer = author_layer();
    let out = layer.process(vec![down(Key::Enter), up(Key::Enter)]);
    assert_eq!(out.commands, [KeyCommand::AuthorAccept]);
    assert_eq!(layer.mode(), Mode::Home);
    assert!(
        !out.kept.iter().any(|e| matches!(
            e,
            Event::Key {
                key: Key::Enter,
                pressed: true,
                ..
            }
        )),
        "the text field never sees Enter"
    );
}

#[test]
fn escape_cancels_and_returns_home() {
    let mut layer = author_layer();
    let out = layer.process(vec![down(Key::Escape), up(Key::Escape)]);
    assert_eq!(out.commands, [KeyCommand::AuthorCancel]);
    assert_eq!(layer.mode(), Mode::Home);
}

#[test]
fn keys_after_enter_in_the_same_frame_are_home_keys() {
    let mut layer = author_layer();
    let mut events = vec![down(Key::Enter), up(Key::Enter)];
    events.extend(letter(Key::S, "s"));
    let out = layer.process(events);
    assert_eq!(
        out.commands,
        [KeyCommand::AuthorAccept, KeyCommand::Simplify]
    );
}

#[test]
fn tab_never_reaches_the_author_line() {
    let mut layer = author_layer();
    let out = layer.process(vec![down(Key::Tab), up(Key::Tab)]);
    assert!(out.kept.is_empty(), "{:?}", out.kept);
    assert!(out.commands.is_empty());
    assert_eq!(layer.mode(), Mode::Author);
}

#[test]
fn ctrl_enter_is_not_plain_enter() {
    // Ctrl+Enter (accept and simplify) comes with the command registry in Phase 5.
    let mut layer = author_layer();
    let out = layer.process(with(Key::Enter, Modifiers::CTRL, None));
    assert!(out.commands.is_empty());
    assert_eq!(layer.mode(), Mode::Author);
}

#[test]
fn the_app_can_reopen_the_author_line() {
    let mut layer = author_layer();
    layer.process(vec![down(Key::Enter), up(Key::Enter)]);
    assert_eq!(layer.mode(), Mode::Home);
    layer.set_mode(Mode::Author);
    let out = layer.process(letter(Key::X, "x"));
    assert_eq!(texts(&out.kept), ["x"], "keys type text again");
}
