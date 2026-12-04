//! The author line and the entry list (P2.8b), driving the whole app headless with
//! `egui_kittest`. These prove the app's logic on synthetic events, not the behaviour of a real
//! keyboard layout (that is the owner's live check). A key press is `Key` down, `Text`, `Key` up.

use acas_app::app::{AUTHOR_ID, AkinoApp};
use acas_app::fonts::install_fonts;
use acas_app::keys::Mode;
use acas_expr::parser::{ParseContext, parse};
use acas_session::Provenance;
use eframe::egui::{self, Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn app() -> Harness<'static, AkinoApp> {
    Harness::builder()
        .with_size([900.0, 600.0])
        .with_max_steps(40)
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, app: &mut AkinoApp| app.show(ui),
            AkinoApp::new().expect("app"),
        )
}

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// One key press with optional text, then a few frames.
fn press_with(h: &mut Harness<'_, AkinoApp>, key: Key, text: Option<&str>) {
    h.event(key_event(key, true));
    if let Some(t) = text {
        h.event(Event::Text(t.into()));
    }
    h.event(key_event(key, false));
    h.run_steps(3);
}

fn press(h: &mut Harness<'_, AkinoApp>, key: Key) {
    press_with(h, key, None);
}

/// A letter key as typed: key and its text.
fn letter(h: &mut Harness<'_, AkinoApp>, c: char) {
    let key = Key::from_name(&c.to_ascii_uppercase().to_string()).expect("letter key");
    press_with(h, key, Some(&c.to_string()));
}

/// Text as the text field receives it (one `Text` event per character).
fn type_text(h: &mut Harness<'_, AkinoApp>, s: &str) {
    for c in s.chars() {
        h.event(Event::Text(c.to_string()));
    }
    h.run_steps(3);
}

/// `A`, the text, `Enter`.
fn author(h: &mut Harness<'_, AkinoApp>, input: &str) {
    letter(h, 'a');
    type_text(h, input);
    press(h, Key::Enter);
}

fn focused_on_author(h: &Harness<'_, AkinoApp>) -> bool {
    h.ctx.memory(|m| m.focused()) == Some(egui::Id::unique(AUTHOR_ID))
}

fn parsed(input: &str, h: &Harness<'_, AkinoApp>) -> acas_expr::Expr {
    let ctx = ParseContext {
        entries: h.state().session().parse_entries(),
        ..Default::default()
    };
    parse(input, &ctx).expect("parses")
}

// ---- start --------------------------------------------------------------------------------------

#[test]
fn starts_empty_in_home() {
    let mut h = app();
    h.run();
    assert!(h.state().session().entries().is_empty());
    assert_eq!(h.state().highlighted(), None);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().author_text(), "");
}

#[test]
fn letters_in_home_do_not_reach_the_author_line() {
    let mut h = app();
    letter(&mut h, 'x');
    letter(&mut h, 's');
    assert_eq!(h.state().author_text(), "");
    assert!(!focused_on_author(&h));
}

// ---- typing an entry ----------------------------------------------------------------------------

#[test]
fn a_focuses_the_author_line_without_typing_a() {
    let mut h = app();
    letter(&mut h, 'a');
    assert_eq!(h.state().mode(), Mode::Author);
    assert!(focused_on_author(&h));
    assert_eq!(h.state().author_text(), "");
}

#[test]
fn typing_then_enter_appends_an_entry() {
    let mut h = app();
    author(&mut h, "x^2+1");
    let app = h.state();
    assert_eq!(app.session().entries().len(), 1);
    let entry = &app.session().entries()[0];
    assert_eq!(entry.expr, parsed("x^2+1", &h));
    assert_eq!(
        entry.input.as_deref(),
        Some("x^2+1"),
        "the input is kept (C4)"
    );
    assert_eq!(entry.provenance, Provenance::Authored);
    assert_eq!(app.highlighted(), Some(1), "the new entry is highlighted");
    assert_eq!(app.author_text(), "", "the author line is cleared");
    assert_eq!(app.mode(), Mode::Home);
    assert!(!focused_on_author(&h));
}

#[test]
fn entry_references_are_resolved() {
    let mut h = app();
    author(&mut h, "x+1");
    author(&mut h, "y");
    author(&mut h, "#1*#2");
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[2].expr, parsed("(x+1)*y", &h));
    assert_eq!(entries[2].input.as_deref(), Some("#1*#2"));
}

#[test]
fn each_entry_is_listed_with_its_number() {
    let mut h = app();
    author(&mut h, "x");
    author(&mut h, "y");
    assert!(h.query_by_label_contains("#1:").is_some());
    assert!(h.query_by_label_contains("#2:").is_some());
    assert!(h.query_by_label_contains("#3:").is_none());
}

#[test]
fn entries_are_typeset() {
    let mut h = app();
    author(&mut h, "x^2+1");
    assert!(h.state().glyphs().atlas().rasterized() > 0);
    assert!(h.state().glyphs().texture_count() > 0);
}

// ---- preview and errors -------------------------------------------------------------------------

#[test]
fn the_author_line_previews_while_typing() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x^2");
    assert!(
        h.state().session().entries().is_empty(),
        "nothing appended yet"
    );
    assert!(
        h.state().glyphs().atlas().rasterized() > 0,
        "the preview is typeset"
    );
}

#[test]
fn a_parse_error_is_shown_with_its_hint() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "#5");
    assert!(
        h.query_by_label_contains("there is no entry #5").is_some(),
        "the error"
    );
    assert!(
        h.query_by_label_contains("there are no entries yet")
            .is_some(),
        "its hint"
    );
}

#[test]
fn enter_on_bad_input_keeps_the_author_line() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x+");
    press(&mut h, Key::Enter);
    assert!(h.state().session().entries().is_empty());
    assert_eq!(h.state().author_text(), "x+", "the text stays for fixing");
    assert_eq!(h.state().mode(), Mode::Author);
    assert!(focused_on_author(&h));
}

#[test]
fn enter_on_an_empty_author_line_appends_nothing() {
    let mut h = app();
    letter(&mut h, 'a');
    press(&mut h, Key::Enter);
    assert!(h.state().session().entries().is_empty());
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn escape_cancels_and_clears_the_author_line() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x+1");
    press(&mut h, Key::Escape);
    assert!(h.state().session().entries().is_empty());
    assert_eq!(h.state().author_text(), "");
    assert_eq!(h.state().mode(), Mode::Home);
    assert!(!focused_on_author(&h));
}

// ---- highlight ----------------------------------------------------------------------------------

#[test]
fn arrows_move_the_highlight_within_the_list() {
    let mut h = app();
    for input in ["a", "b", "c"] {
        author(&mut h, input);
    }
    assert_eq!(h.state().highlighted(), Some(3));
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().highlighted(), Some(2));
    press(&mut h, Key::ArrowUp);
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().highlighted(), Some(1), "stops at the first");
    press(&mut h, Key::ArrowDown);
    assert_eq!(h.state().highlighted(), Some(2));
    press(&mut h, Key::End);
    assert_eq!(h.state().highlighted(), Some(3));
    press(&mut h, Key::ArrowDown);
    assert_eq!(h.state().highlighted(), Some(3), "stops at the last");
    press(&mut h, Key::Home);
    assert_eq!(h.state().highlighted(), Some(1));
}

#[test]
fn arrows_in_an_empty_list_do_nothing() {
    let mut h = app();
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::End);
    assert_eq!(h.state().highlighted(), None);
}
