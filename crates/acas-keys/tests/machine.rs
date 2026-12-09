//! The key machine (implementation-plan P5.4; ADR 0017 items 2–8; ADR 0026 §5; spike S5 #1–#5,
//! #9). Ported from the Phase 2 key layer's tests (`crates/acas-app/tests/keys.rs`). A real key
//! press arrives as press, text, release (the order egui-winit sends), and the text may come
//! one frame later; the app gives the mode with every event, so a test changes the mode by
//! hand where a command would.

use acas_commands::{CommandId, Mode, Registry};
use acas_keys::{Key, KeyEvent, KeyMachine, KeyMap, KeyOutcome, Mods};

use KeyOutcome::{Consumed, Pass, Pending};
use Mode::{Author, Home, Select};

const SHIFT: Mods = Mods {
    shift: true,
    ctrl: false,
    alt: false,
};
const CTRL: Mods = Mods {
    shift: false,
    ctrl: true,
    alt: false,
};
const ALT: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: true,
};
const CTRL_ALT: Mods = Mods {
    shift: false,
    ctrl: true,
    alt: true,
};

fn press(key: Key) -> KeyEvent {
    press_with(key, Mods::default())
}

fn press_with(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent::Press {
        key,
        mods,
        repeat: false,
    }
}

fn repeat(key: Key) -> KeyEvent {
    KeyEvent::Press {
        key,
        mods: Mods::default(),
        repeat: true,
    }
}

fn release(key: Key) -> KeyEvent {
    KeyEvent::Release {
        key,
        mods: Mods::default(),
    }
}

fn text(s: &str) -> KeyEvent {
    KeyEvent::Text(s.into())
}

fn letter(c: char) -> Key {
    Key::Letter(c)
}

fn command(id: &str) -> KeyOutcome {
    KeyOutcome::Command(CommandId::new(id))
}

/// A machine with the default key map.
struct Keys {
    machine: KeyMachine,
    map: KeyMap,
}

impl Keys {
    fn new() -> Self {
        Self {
            machine: KeyMachine::new(),
            map: KeyMap::defaults(&Registry::builtin()),
        }
    }

    fn feed(&mut self, mode: Mode, event: KeyEvent) -> KeyOutcome {
        self.machine.feed(mode, &self.map, &event)
    }

    /// Feeds every event in `mode`, collecting the outcomes.
    fn all(&mut self, mode: Mode, events: Vec<KeyEvent>) -> Vec<KeyOutcome> {
        events.into_iter().map(|e| self.feed(mode, e)).collect()
    }

    /// A typed letter (press, text, release) in `mode`.
    fn typed(&mut self, mode: Mode, c: char) -> Vec<KeyOutcome> {
        let upper = c.to_ascii_uppercase();
        self.all(
            mode,
            vec![
                press(letter(upper)),
                text(&c.to_string()),
                release(letter(upper)),
            ],
        )
    }
}

// ---------------------------------------------------------------- Home

#[test]
fn s_in_home_simplifies_and_upper_case_too() {
    let mut k = Keys::new();
    assert_eq!(
        k.typed(Home, 's'),
        [command("algebra.simplify"), Consumed, Consumed]
    );
    assert_eq!(
        k.feed(Home, press_with(letter('S'), SHIFT)),
        command("algebra.simplify")
    );
}

#[test]
fn alt_s_and_ctrl_alt_s_are_not_s() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Home, press_with(letter('S'), ALT)), Pass);
    assert_eq!(k.feed(Home, press_with(letter('S'), CTRL_ALT)), Pass);
}

#[test]
fn ctrl_s_saves_and_an_unbound_ctrl_chord_passes() {
    let mut k = Keys::new();
    assert_eq!(
        k.feed(Home, press_with(letter('S'), CTRL)),
        command("session.save")
    );
    // Ctrl+Q is Quit since P6.4; Ctrl+J is unbound.
    assert_eq!(k.feed(Home, press_with(letter('J'), CTRL)), Pass);
}

#[test]
fn arrows_home_and_end_navigate() {
    let mut k = Keys::new();
    let outcomes = k.all(
        Home,
        vec![
            press(Key::Up),
            press(Key::Down),
            press(Key::Home),
            press(Key::End),
        ],
    );
    assert_eq!(
        outcomes,
        [
            command("nav.prev"),
            command("nav.next"),
            command("nav.first"),
            command("nav.last")
        ]
    );
}

#[test]
fn a_repeated_command_key_runs_once_but_navigation_repeats() {
    let mut k = Keys::new();
    let held_s = k.all(
        Home,
        vec![
            press(letter('S')),
            text("s"),
            repeat(letter('S')),
            text("s"),
            release(letter('S')),
        ],
    );
    assert_eq!(
        held_s,
        [
            command("algebra.simplify"),
            Consumed,
            Consumed,
            Consumed,
            Consumed
        ]
    );
    let held_down = k.all(
        Home,
        vec![press(Key::Down), repeat(Key::Down), repeat(Key::Down)],
    );
    assert_eq!(
        held_down,
        [
            command("nav.next"),
            command("nav.next"),
            command("nav.next")
        ]
    );
}

#[test]
fn home_lets_no_plain_key_or_text_through() {
    let mut k = Keys::new();
    assert_eq!(k.typed(Home, 'q'), [Consumed, Consumed, Consumed]);
    assert_eq!(k.feed(Home, press(Key::Digit(7))), Consumed);
    assert_eq!(k.feed(Home, text("ñ")), Consumed);
}

#[test]
fn help_lets_no_plain_key_or_text_through_and_esc_closes_it() {
    // P9.1a: the help pane has no text field, so like Home it keeps every plain key.
    let mut k = Keys::new();
    assert_eq!(k.typed(Mode::Help, 'q'), [Consumed, Consumed, Consumed]);
    assert_eq!(k.feed(Mode::Help, text("ñ")), Consumed);
    assert_eq!(
        k.feed(Mode::Help, press(Key::Escape)),
        command("help.close")
    );
    assert_eq!(k.feed(Mode::Help, release(Key::Escape)), Consumed);
    assert_eq!(k.feed(Mode::Help, press(Key::F(1))), command("help.close"));
}

#[test]
fn a_released_ctrl_chord_passes_in_home() {
    let mut k = Keys::new();
    assert_eq!(
        k.feed(
            Home,
            KeyEvent::Release {
                key: letter('Q'),
                mods: CTRL
            }
        ),
        Pass
    );
}

// ---------------------------------------------------------------- text swallow (S5 #2)

#[test]
fn a_starts_the_author_line_without_typing_a() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Home, press(letter('A'))), command("author.start"));
    // The app is now in Author mode: the `a` is swallowed, the release passes.
    assert_eq!(k.feed(Author, text("a")), Consumed);
    assert_eq!(k.feed(Author, release(letter('A'))), Pass);
}

#[test]
fn a_in_select_starts_the_author_line_without_typing_a() {
    // ADR 0034: `A` is bound in Select too, so a selected part can be carried into the author
    // line; once in Author mode the `a` is swallowed, as from Home.
    let mut k = Keys::new();
    assert_eq!(k.feed(Select, press(letter('A'))), command("author.start"));
    assert_eq!(k.feed(Author, text("a")), Consumed);
    assert_eq!(k.feed(Author, release(letter('A'))), Pass);
}

#[test]
fn only_the_first_text_is_swallowed() {
    let mut k = Keys::new();
    k.feed(Home, press(letter('A')));
    assert_eq!(k.feed(Author, text("a")), Consumed);
    assert_eq!(k.typed(Author, 'x'), [Pass, Pass, Pass]);
}

#[test]
fn another_key_press_cancels_the_swallow() {
    let mut k = Keys::new();
    k.feed(Home, press(letter('A')));
    assert_eq!(k.feed(Author, press(letter('B'))), Pass);
    assert_eq!(k.feed(Author, text("b")), Pass, "the text belongs to B");
}

#[test]
fn a_modifier_key_press_does_not_cancel_the_swallow() {
    let mut k = Keys::new();
    k.feed(Home, press(letter('A')));
    k.feed(Author, press(Key::Modifier));
    assert_eq!(k.feed(Author, text("a")), Consumed);
}

#[test]
fn an_unbound_key_swallows_nothing() {
    // S5 #2: an unbound Shift+' must still deliver its `?`.
    let mut k = Keys::new();
    assert_eq!(k.typed(Author, 'x'), [Pass, Pass, Pass]);
    assert_eq!(k.feed(Author, press_with(Key::Other, SHIFT)), Pass);
    assert_eq!(k.feed(Author, text("?")), Pass);
}

// ---------------------------------------------------------------- punctuation by text (S5 #3)

#[test]
fn a_question_mark_shows_the_keys_in_home() {
    // Spanish layout: `?` is Shift + the key right of `0`, which is no letter.
    let mut k = Keys::new();
    assert_eq!(k.feed(Home, press_with(Key::Other, SHIFT)), Consumed);
    assert_eq!(k.feed(Home, text("?")), command("help.keys"));
}

#[test]
fn n_tilde_types_in_the_author_line() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Author, press(Key::Other)), Pass);
    assert_eq!(k.feed(Author, text("ñ")), Pass);
}

// ---------------------------------------------------------------- Author

#[test]
fn letters_in_the_author_line_are_text_not_commands() {
    let mut k = Keys::new();
    assert_eq!(k.typed(Author, 's'), [Pass, Pass, Pass]);
    assert_eq!(k.typed(Author, 'a'), [Pass, Pass, Pass]);
}

#[test]
fn enter_accepts_and_escape_cancels() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Author, press(Key::Enter)), command("author.accept"));
    assert_eq!(k.feed(Author, press(Key::Escape)), command("author.cancel"));
}

#[test]
fn ctrl_enter_accepts_and_simplifies() {
    let mut k = Keys::new();
    assert_eq!(
        k.feed(Author, press_with(Key::Enter, CTRL)),
        command("author.accept_simplify")
    );
}

#[test]
fn keys_after_enter_in_the_same_frame_are_home_keys() {
    // The app leaves Author mode after the accept; the next event is fed in Home.
    let mut k = Keys::new();
    assert_eq!(k.feed(Author, press(Key::Enter)), command("author.accept"));
    assert_eq!(k.feed(Home, release(Key::Enter)), Consumed);
    assert_eq!(
        k.feed(Home, press(letter('S'))),
        command("algebra.simplify")
    );
}

#[test]
fn tab_never_reaches_the_author_line() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Author, press(Key::Tab)), Consumed);
    assert_eq!(k.feed(Author, release(Key::Tab)), Consumed);
}

#[test]
fn f1_helps_in_the_author_line_too() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Author, press(Key::F(1))), command("help.context"));
}

// ---------------------------------------------------------------- prefixes

#[test]
fn c_then_d_differentiates() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Home, press(letter('C'))), Pending);
    assert_eq!(k.machine.pending().len(), 1);
    assert_eq!(k.feed(Home, text("c")), Consumed);
    assert_eq!(k.feed(Home, release(letter('C'))), Consumed);
    assert_eq!(k.feed(Home, press(letter('D'))), command("calculus.diff"));
    assert!(!k.machine.has_pending());
}

#[test]
fn a_prefix_gives_each_letter_a_fresh_namespace() {
    let mut k = Keys::new();
    k.feed(Home, press(letter('C')));
    assert_eq!(k.feed(Home, press(letter('S'))), command("calculus.sum"));
    assert_eq!(
        k.feed(Home, press(letter('S'))),
        command("algebra.simplify")
    );
}

#[test]
fn escape_cancels_a_prefix() {
    let mut k = Keys::new();
    k.feed(Home, press(letter('C')));
    assert_eq!(k.feed(Home, press(Key::Escape)), Consumed);
    assert!(!k.machine.has_pending());
    assert_eq!(
        k.feed(Home, press(letter('S'))),
        command("algebra.simplify")
    );
}

#[test]
fn an_unbound_key_after_a_prefix_cancels_it_and_runs_nothing() {
    let mut k = Keys::new();
    k.feed(Home, press(letter('C')));
    assert_eq!(k.feed(Home, press(letter('X'))), Consumed);
    assert!(!k.machine.has_pending());
}

#[test]
fn reset_clears_a_pending_prefix() {
    let mut k = Keys::new();
    k.feed(Home, press(letter('C')));
    k.machine.reset();
    assert!(!k.machine.has_pending());
    assert_eq!(
        k.feed(Home, press(letter('S'))),
        command("algebra.simplify")
    );
}

// ---------------------------------------------------------------- Alt alone (S5 #5)

#[test]
fn alt_alone_opens_the_menu() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Home, press_with(Key::AltLeft, ALT)), Consumed);
    assert_eq!(k.feed(Home, release(Key::AltLeft)), command("menu.open"));
}

#[test]
fn alt_with_a_key_is_no_menu() {
    let mut k = Keys::new();
    k.feed(Home, press_with(Key::AltLeft, ALT));
    k.feed(Home, press_with(letter('S'), ALT));
    assert_ne!(k.feed(Home, release(Key::AltLeft)), command("menu.open"));
}

#[test]
fn alt_alone_does_nothing_where_the_menu_is_not_bound() {
    let mut k = Keys::new();
    k.feed(Author, press_with(Key::AltLeft, ALT));
    assert_eq!(k.feed(Author, release(Key::AltLeft)), Pass);
}

// ---------------------------------------------------------------- Select

#[test]
fn select_mode_has_its_own_keys() {
    let mut k = Keys::new();
    assert_eq!(k.feed(Select, press(Key::Up)), command("select.parent"));
    assert_eq!(k.feed(Select, repeat(Key::Up)), command("select.parent"));
    assert_eq!(
        k.feed(Select, press(letter('S'))),
        command("algebra.simplify")
    );
    assert_eq!(k.feed(Select, press(Key::Escape)), command("select.exit"));
    assert_eq!(k.feed(Select, text("q")), Consumed);
}

// ---------------------------------------------------------------- Shift on named keys (P6.2a)

/// The default map plus `Shift+Tab` → `form.prev` in Home, for the Shift class (the real form
/// bindings come with P6.2b).
fn with_shift_tab() -> Keys {
    let mut keys = Keys::new();
    keys.map.bind(
        Home,
        acas_keys::KeySeq::parse("Shift+Tab").expect("parses"),
        CommandId::new("form.prev"),
    );
    keys
}

#[test]
fn shift_tab_matches_its_own_binding_and_tab_does_not() {
    let mut keys = with_shift_tab();
    assert_eq!(
        keys.feed(Home, press_with(Key::Tab, SHIFT)),
        command("form.prev")
    );
    assert_eq!(
        keys.feed(Home, press(Key::Tab)),
        Consumed,
        "plain Tab is unbound in Home"
    );
}

#[test]
fn shift_arrow_is_not_the_arrow() {
    // ↑ is `nav.prev`; Shift+↑ is a different chord (Phase 7's crosshair step ×10).
    let mut keys = Keys::new();
    assert_eq!(keys.feed(Home, press(Key::Up)), command("nav.prev"));
    assert_eq!(keys.feed(Home, press_with(Key::Up, SHIFT)), Consumed);
}

#[test]
fn shift_letters_are_still_plain() {
    // Upper-case S is still Simplify.
    let mut keys = Keys::new();
    assert_eq!(
        keys.feed(Home, press_with(letter('S'), SHIFT)),
        command("algebra.simplify")
    );
}

// ---------------------------------------------------------------- Palette (P6.5)

#[test]
fn letters_reach_the_palette_s_text_field() {
    // In Palette mode the query field takes every unbound key and text, as in Form and Menu.
    let mut k = Keys::new();
    assert_eq!(k.typed(Mode::Palette, 's'), [Pass, Pass, Pass]);
    assert_eq!(
        k.feed(Mode::Palette, press(Key::Escape)),
        command("palette.close")
    );
}
