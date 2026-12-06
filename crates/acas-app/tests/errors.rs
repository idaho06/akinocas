//! Error display (implementation-plan P6.8): a parse error on the author line puts the caret at
//! the error and underlines the offending span, with the hint below (as Derive put the cursor
//! where the error was); a form field's error shows under the field (P6.2c); engine errors and
//! refusals use the error colour on the status line. With the two Phase 6 follow-ups: the
//! status line's middle text is set apart from the settings, and a tall formula fits inside its
//! highlighted row.

mod common;
use common::*;

use acas_app::app::AUTHOR_ID;
use acas_commands::Mode;
use eframe::egui::{self, Color32, Key, Rect, Shape, pos2};
use egui_kittest::kittest::Queryable;

fn error_colour(h: &App) -> Color32 {
    h.ctx.global_style().visuals.error_fg_color
}

/// The author line's caret, as a char index.
fn author_caret(h: &App) -> usize {
    egui::text_edit::TextEditState::load(&h.ctx, egui::Id::unique(AUTHOR_ID))
        .and_then(|s| s.cursor.char_range())
        .expect("the author line has a caret")
        .primary
        .index
        .into()
}

/// The line segments of the last frame stroked in `colour`.
fn segments_in(h: &App, colour: Color32) -> Vec<[egui::Pos2; 2]> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::LineSegment { points, stroke } if stroke.color == colour => Some(points),
            _ => None,
        })
        .collect()
}

/// The colour the text shape showing exactly `text` is drawn in.
fn text_colour(h: &App, text: &str) -> Color32 {
    shapes(h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == text => {
                Some(t.galley.job.sections.first()?.format.color)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text shape {text:?}"))
}

// ---------------------------------------------------------------- the author line

#[test]
fn a_parse_error_puts_the_caret_at_the_error() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "2+*3");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Author, "the line stays");
    assert_eq!(h.state().author_text(), "2+*3");
    assert_eq!(author_caret(&h), 2, "on the `*`");
}

#[test]
fn a_parse_error_underlines_the_span_in_the_error_colour() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "2+*3");
    press(&mut h, Key::Enter);
    let underlines = segments_in(&h, error_colour(&h));
    assert_eq!(underlines.len(), 1, "{underlines:?}");
    let [from, to] = underlines[0];
    assert!((from.y - to.y).abs() < 0.01, "horizontal");
    assert!(to.x > from.x, "under some text");
}

#[test]
fn the_underline_goes_once_the_line_is_edited() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "2+*3");
    press(&mut h, Key::Enter);
    type_text(&mut h, "4");
    assert!(segments_in(&h, error_colour(&h)).is_empty());
}

#[test]
fn the_hint_shows_below_the_line() {
    // E2/F2: `sin 2x` is ambiguous, and its hint says how to write it.
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "sin 2x");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Author);
    assert!(h.query_by_label_contains("write ").is_some());
}

#[test]
fn a_line_that_parses_has_no_underline() {
    let mut h = app();
    author(&mut h, "2+3");
    assert!(segments_in(&h, error_colour(&h)).is_empty());
}

// ---------------------------------------------------------------- the status line

#[test]
fn a_refusal_is_drawn_in_the_error_colour() {
    let mut h = app();
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    let text = "Simplify: no entry highlighted";
    assert_eq!(h.state().status_text(), text);
    assert_eq!(text_colour(&h, text), error_colour(&h));
}

#[test]
fn the_origin_is_set_apart_from_the_settings() {
    // Phase 6 follow-up (owner's P6.3 live check): `… · rad typed` read as one more setting.
    let mut h = app();
    author(&mut h, "x");
    let settings = h.get_by_label("HOME · char · normal · real · rad").rect();
    let origin = h.get_by_label("typed").rect();
    assert!(
        origin.left() - settings.right() >= 16.0,
        "gap {}",
        origin.left() - settings.right()
    );
}

// ---------------------------------------------------------------- a tall formula

/// The bounds of every glyph mesh of the last frame.
fn ink_bounds(h: &App) -> Rect {
    let mut rect = Rect::NOTHING;
    for mesh in glyph_meshes(h) {
        for v in &mesh.vertices {
            rect.extend_with(v.pos);
        }
    }
    rect
}

#[test]
fn a_tall_formula_fits_inside_its_highlighted_row() {
    // Phase 6 follow-up (owner's P6.9 live check): the top glyph poked out of the row's fill.
    let mut h = app();
    author(&mut h, "a/(b/(c/(d/e)))/33");
    let fill = h.ctx.global_style().visuals.selection.bg_fill;
    let row = shapes(&h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Rect(r) if r.fill == fill => Some(r.rect),
            _ => None,
        })
        .expect("the highlighted row");
    let ink = ink_bounds(&h);
    let grown = row.expand(0.5);
    assert!(
        grown.contains(pos2(ink.left(), ink.top()))
            && grown.contains(pos2(ink.right(), ink.bottom())),
        "ink {ink:?} outside the row {row:?}"
    );
}
