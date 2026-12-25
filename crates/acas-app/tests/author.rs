//! The author line and the entry list, driving the whole app headless with
//! `egui_kittest`. These prove the app's logic on synthetic events, not the behaviour of a real
//! keyboard layout. A key press is `Key` down, `Text`, `Key` up.

mod common;
use common::*;

use acas_app::app::AUTHOR_ID;
use acas_commands::Mode;
use acas_expr::build::*;
use acas_expr::parser::{InputMode, parse};
use acas_session::Provenance;
use eframe::egui::{self, Key};
use egui_kittest::kittest::Queryable;

fn focused_on_author(h: &App) -> bool {
    h.ctx.memory(|m| m.focused()) == Some(egui::Id::unique(AUTHOR_ID))
}

fn parsed(input: &str, h: &App) -> acas_expr::Expr {
    parse(input, &h.state().session().parse_context()).expect("parses")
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
    assert_eq!(entry.expr(), Some(&parsed("x^2+1", &h)));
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
    assert_eq!(entries[2].expr(), Some(&parsed("(x+1)*y", &h)));
    assert_eq!(entries[2].input.as_deref(), Some("#1*#2"));
}

#[test]
fn the_author_line_knows_the_sessions_definitions() {
    // `ab := 5` makes `ab` a known name, so `2ab` is 2·ab, not 2·a·b
    let mut h = app();
    author(&mut h, "ab:=5");
    author(&mut h, "2ab");
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].expr(), Some(&mul(vec![int(2), sym("ab")])));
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
fn a_number_glued_to_a_variable_is_warned_about_while_typing_and_after_enter() {
    let warning = "did you mean a subscript `x_0`?";
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x0+1");
    assert!(
        h.query_by_label_contains(warning).is_some(),
        "under the preview"
    );
    press(&mut h, Key::Enter);
    assert_eq!(h.state().session().entries().len(), 1);
    assert!(
        h.query_by_label_contains(warning).is_some(),
        "on the status line"
    );
}

#[test]
fn a_line_that_reads_as_written_previews_without_a_warning() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x_0+1");
    assert!(h.query_by_label_contains("subscript `").is_none());
}

#[test]
fn a_trailing_equals_previews_like_enter_accepts_it() {
    let mut h = app();
    let rejected = parse("x+1=", &h.state().session().parse_context())
        .expect_err("plain parse refuses a trailing `=`")
        .kind
        .to_string();
    letter(&mut h, 'a');
    type_text(&mut h, "x+1=");
    assert!(
        h.query_by_label_contains(&rejected).is_none(),
        "the guess form is not an error"
    );
    assert!(
        h.state().glyphs().atlas().rasterized() > 0,
        "the preview is typeset"
    );
}

#[test]
fn a_chained_relation_with_a_trailing_equals_still_shows_its_error() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x=1=");
    assert!(
        h.query_by_label_contains("relations cannot be chained")
            .is_some()
    );
}

/// The preview's glyphs as the sizes of their quads: the same text reads as the same glyphs at
/// whatever offset the field sits.
fn preview_glyph_sizes(h: &App) -> Vec<(f32, f32)> {
    glyph_meshes(h)
        .iter()
        .map(|m| {
            let (mut lo, mut hi) = (
                egui::pos2(f32::MAX, f32::MAX),
                egui::pos2(f32::MIN, f32::MIN),
            );
            for v in &m.vertices {
                lo = lo.min(v.pos);
                hi = hi.max(v.pos);
            }
            ((hi.x - lo.x), (hi.y - lo.y))
        })
        .collect()
}

fn switch_input_mode(h: &mut App) {
    alt_letter(h, 's');
    letter(h, 'i');
    press(h, Key::ArrowRight);
    letter(h, 'w');
}

#[test]
fn the_preview_follows_a_settings_change_that_keeps_the_entry_count() {
    // The reference: the same text typed after the switch.
    let mut word = app();
    switch_input_mode(&mut word);
    assert_eq!(
        word.state().session().settings().input_mode,
        InputMode::Word
    );
    letter(&mut word, 'a');
    type_text(&mut word, "a2");
    let word_sizes = preview_glyph_sizes(&word);

    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "a2");
    let char_sizes = preview_glyph_sizes(&h);
    assert_ne!(
        char_sizes, word_sizes,
        "the two modes read `a2` differently"
    );

    switch_input_mode(&mut h);
    assert_eq!(h.state().session().settings().input_mode, InputMode::Word);
    assert_eq!(h.state().author_text(), "a2", "the text stays");
    h.run_steps(3);
    assert_eq!(preview_glyph_sizes(&h), word_sizes);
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
