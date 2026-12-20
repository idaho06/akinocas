//! How a comment looks: its markup is drawn (bold, sizes, links), a long comment wraps within
//! the list, an edit refreshes its row, and the author line previews the formatted comment.

mod common;
use common::*;

use acas_app::fonts::bold_family;
use eframe::egui::{Key, Shape, epaint::TextShape};

/// The text shapes of the last frame.
fn texts(h: &App) -> Vec<TextShape> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t),
            _ => None,
        })
        .collect()
}

/// The text shape that shows exactly `text`.
fn text_shape(h: &App, text: &str) -> TextShape {
    texts(h)
        .into_iter()
        .find(|t| t.galley.text() == text)
        .unwrap_or_else(|| {
            let all: Vec<String> = texts(h)
                .iter()
                .map(|t| t.galley.text().to_string())
                .collect();
            panic!("no text shape {text:?} among {all:?}")
        })
}

fn row_height(t: &TextShape) -> f32 {
    t.galley.size().y
}

#[test]
fn a_comment_row_shows_its_text_without_the_markup() {
    let mut h = app();
    author(&mut h, "\"Hello **bold** *it* world");
    let shape = text_shape(&h, "Hello bold it world");
    let bold = bold_family();
    assert!(
        shape
            .galley
            .job
            .sections
            .iter()
            .any(|s| s.format.font_id.family == bold),
        "a bold section"
    );
    assert!(
        shape.galley.job.sections.iter().any(|s| s.format.italics),
        "an italic section"
    );
    assert_eq!(h.state().highlighted(), Some(1));
}

#[test]
fn the_sizes_grow_the_row() {
    let mut h = app();
    author(&mut h, "\"normal");
    author(&mut h, "\"## medium");
    author(&mut h, "\"# large");
    let normal = row_height(&text_shape(&h, "normal"));
    let medium = row_height(&text_shape(&h, "medium"));
    let large = row_height(&text_shape(&h, "large"));
    assert!(medium > normal * 1.15, "{medium} vs {normal}");
    assert!(large > medium * 1.1, "{large} vs {medium}");
}

#[test]
fn a_long_comment_wraps_within_the_list() {
    let words = "word ".repeat(120);
    let mut h = app();
    author(&mut h, &format!("\"{words}"));
    let shape = text_shape(&h, words.trim_end());
    assert!(shape.galley.rows.len() > 1, "wrapped");
    assert!(
        shape.galley.size().x <= 900.0,
        "{} fits in the window",
        shape.galley.size().x
    );
    // The row is as tall as its wrapped text, so the next row does not overlap it.
    author(&mut h, "x");
    let next = texts(&h)
        .into_iter()
        .find(|t| t.galley.text() == "#2:")
        .expect("the label of #2");
    let comment = text_shape(&h, words.trim_end());
    assert!(
        next.pos.y >= comment.pos.y + comment.galley.size().y - 1.0,
        "{} vs {}",
        next.pos.y,
        comment.pos.y + comment.galley.size().y
    );
}

#[test]
fn a_centered_comment_is_centered_in_its_row() {
    let mut h = app();
    author(&mut h, "\"->mid<-");
    let shape = text_shape(&h, "mid");
    assert_eq!(shape.galley.job.halign, eframe::egui::Align::Center);
}

#[test]
fn a_link_shows_the_current_position_and_a_deleted_target_a_question_mark() {
    let mut h = app();
    author(&mut h, "x");
    author(&mut h, "\"see #1");
    text_shape(&h, "see #1");
    // Delete #1: the comment is now #1 and its link is dead.
    press(&mut h, Key::ArrowUp);
    press(&mut h, Key::Delete);
    text_shape(&h, "see #?");
}

#[test]
fn editing_a_comment_refreshes_its_row() {
    let mut h = app();
    author(&mut h, "\"short");
    text_shape(&h, "short");
    let before = text_shape(&h, "short").galley.size().x;
    press(&mut h, Key::F2);
    // The author line holds `"short`; replace it with a longer, formatted text.
    for _ in 0.."\"short".len() {
        press(&mut h, Key::Backspace);
    }
    type_text(&mut h, "\"a **considerably** longer replacement text");
    press(&mut h, Key::Enter);
    let shape = text_shape(&h, "a considerably longer replacement text");
    assert!(shape.galley.size().x > before * 3.0, "wider than before");
    assert!(texts(&h).iter().all(|t| t.galley.text() != "short"));
}

#[test]
fn the_author_line_previews_the_formatted_comment() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "\"Note **x**");
    let preview = text_shape(&h, "Note x");
    assert!(
        preview
            .galley
            .job
            .sections
            .iter()
            .any(|s| s.format.font_id.family == bold_family()),
        "a bold section in the preview"
    );
}

#[test]
fn a_comment_with_a_missing_link_shows_no_preview_text() {
    let mut h = app();
    letter(&mut h, 'a');
    type_text(&mut h, "\"see #9");
    assert!(texts(&h).iter().all(|t| t.galley.text() != "see #9"));
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), acas_commands::Mode::Author);
}

#[test]
fn a_theme_change_lays_the_comments_out_again() {
    // egui rebuilds its glyph atlas when the theme changes, so a galley kept from before
    // draws nothing afterwards: the row must take a fresh galley from egui each frame.
    let mut h = app();
    author(&mut h, "\"Visible after a theme change");
    let before = text_shape(&h, "Visible after a theme change");
    h.ctx.set_theme(eframe::egui::ThemePreference::Dark);
    h.run_steps(3);
    h.ctx.set_theme(eframe::egui::ThemePreference::Light);
    h.run_steps(3);
    let after = text_shape(&h, "Visible after a theme change");
    assert!(
        !std::sync::Arc::ptr_eq(&before.galley, &after.galley),
        "the comment is still drawn with a galley laid out before the theme change"
    );
}

#[test]
fn a_theme_change_gives_the_links_the_new_colours() {
    let mut h = app();
    author(&mut h, "x");
    author(&mut h, "\"see #1");
    h.ctx.set_theme(eframe::egui::ThemePreference::Dark);
    h.run_steps(3);
    h.ctx.set_theme(eframe::egui::ThemePreference::Light);
    h.run_steps(3);
    let link = h.ctx.global_style().visuals.hyperlink_color;
    let shape = text_shape(&h, "see #1");
    assert!(
        shape
            .galley
            .job
            .sections
            .iter()
            .any(|s| s.format.color == link),
        "a link in the current hyperlink colour {link:?}"
    );
}
