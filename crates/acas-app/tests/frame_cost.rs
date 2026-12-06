//! Per-frame cost (implementation-plan P6.9): a repaint that changes nothing lays out no formula
//! again, the author preview is laid out once per edit, and only the visible rows are drawn.

mod common;
use common::*;

/// `n` one-letter entries, typed on the author line (the last one highlighted, so the list is
/// scrolled to the bottom).
fn app_with_entries(n: usize) -> App {
    let mut h = app();
    for _ in 0..n {
        author(&mut h, "k");
    }
    h
}

#[test]
fn a_repaint_lays_out_no_entry_again() {
    let mut h = app_with_entries(3);
    let before = h.state().layouts();
    assert!(before > 0, "the entries were laid out once");
    h.run_steps(5);
    assert_eq!(h.state().layouts(), before);
}

#[test]
fn a_repaint_with_many_entries_lays_out_none_of_them_again() {
    let mut h = app_with_entries(60);
    let before = h.state().layouts();
    h.run_steps(5);
    assert_eq!(h.state().layouts(), before);
}

#[test]
fn moving_the_highlight_lays_out_nothing_new() {
    // The rows' contents do not change with the highlight (only their colours do).
    let mut h = app_with_entries(3);
    let before = h.state().layouts();
    press(&mut h, eframe::egui::Key::ArrowUp);
    press(&mut h, eframe::egui::Key::ArrowUp);
    assert_eq!(h.state().highlighted(), Some(1));
    assert_eq!(h.state().layouts(), before);
}

#[test]
fn an_idle_author_line_does_not_lay_out_its_preview_again() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x+1");
    let before = h.state().layouts();
    assert!(before > 0, "the preview was laid out");
    h.run_steps(5);
    assert_eq!(h.state().layouts(), before);
}

#[test]
fn an_edit_lays_out_the_preview_once() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "x+1");
    let before = h.state().layouts();
    type_text(&mut h, "2");
    assert_eq!(h.state().layouts(), before + 1);
}

#[test]
fn only_the_visible_rows_are_drawn() {
    // 60 one-glyph rows in a 600-point-high window: at most a couple of dozen fit, so a frame
    // that painted every row would draw 60 glyph meshes.
    let mut h = app_with_entries(60);
    h.run_steps(2);
    let drawn = glyph_meshes(&h).len();
    assert!(drawn < 40, "{drawn} glyph meshes drawn for 60 entries");
    assert!(drawn > 0, "the visible rows are drawn");
}

#[test]
fn the_highlighted_last_row_is_drawn_after_scrolling() {
    // Owner's live check (2026-12-06): with the list scrolled, the visible range was taken from
    // the screen clip rect instead of the content viewport, so the last rows were not painted.
    let mut h = app_with_entries(40);
    h.run_steps(2);
    let visuals = h.ctx.global_style().visuals.clone();
    let highlight_ink = visuals.selection.stroke.color;
    let inked = glyph_meshes(&h)
        .iter()
        .any(|m| m.vertices.iter().any(|v| v.color == highlight_ink));
    assert_eq!(h.state().highlighted(), Some(40));
    assert!(inked, "the highlighted row #40 is not drawn");
}

#[test]
fn going_to_the_first_entry_draws_it() {
    let mut h = app_with_entries(40);
    press(&mut h, eframe::egui::Key::Home);
    h.run_steps(2);
    let visuals = h.ctx.global_style().visuals.clone();
    let highlight_ink = visuals.selection.stroke.color;
    let inked = glyph_meshes(&h)
        .iter()
        .any(|m| m.vertices.iter().any(|v| v.color == highlight_ink));
    assert_eq!(h.state().highlighted(), Some(1));
    assert!(inked, "the highlighted row #1 is not drawn");
}
