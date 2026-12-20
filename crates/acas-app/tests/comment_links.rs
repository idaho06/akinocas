//! Links in a comment row: a click on a live link follows it, the pointer over a link is a
//! pointing hand, the focused link of the highlighted comment is outlined, and a click anywhere
//! else on the row, or on a dead link, only highlights the row.

mod common;
use common::*;

use eframe::egui::{
    CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, Shape, epaint::TextShape,
    text::CCursor, vec2,
};

fn click(h: &mut App, at: Pos2) {
    h.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
}

/// The text shape that shows exactly `text`.
fn text_shape(h: &App, text: &str) -> TextShape {
    shapes(h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == text => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text shape {text:?}"))
}

/// A point on screen inside the character `index` of the text shape `text`.
fn char_point(h: &App, text: &str, index: usize) -> Pos2 {
    let shape = text_shape(h, text);
    let rect = shape.galley.pos_from_cursor(CCursor::new(index));
    shape.pos + vec2(rect.min.x + 3.0, rect.center().y)
}

/// The outlined rectangles of the last frame: the ones with a stroke and no fill.
fn outlines(h: &App) -> Vec<eframe::egui::Rect> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.stroke.width > 0.0 && r.fill.a() == 0 => Some(r.rect),
            _ => None,
        })
        .collect()
}

/// `x` (#1), `y` (#2) and the comment `see #1 and #2` (#3), highlighted.
fn with_links() -> App {
    let mut h = app();
    author(&mut h, "x");
    author(&mut h, "y");
    author(&mut h, "\"see #1 and #2");
    h
}

const TEXT: &str = "see #1 and #2";

#[test]
fn a_click_on_a_link_follows_it() {
    let mut h = with_links();
    assert_eq!(h.state().highlighted(), Some(3));
    let at = char_point(&h, TEXT, 4);
    click(&mut h, at);
    assert_eq!(h.state().highlighted(), Some(1));
    let mut h = with_links();
    let at = char_point(&h, TEXT, 11);
    click(&mut h, at);
    assert_eq!(h.state().highlighted(), Some(2));
}

#[test]
fn a_click_elsewhere_on_a_comment_only_highlights_its_row() {
    let mut h = with_links();
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().highlighted(), Some(2));
    let at = char_point(&h, TEXT, 1);
    click(&mut h, at);
    assert_eq!(h.state().highlighted(), Some(3));
}

#[test]
fn a_click_on_a_dead_link_only_highlights_the_row() {
    let mut h = with_links();
    // Delete #1 (x): the comment is now #2, its first link shows `#?`.
    press(&mut h, Key::Home);
    press(&mut h, Key::Delete);
    assert_eq!(h.state().highlighted(), Some(1));
    let at = char_point(&h, "see #? and #1", 4);
    click(&mut h, at);
    assert_eq!(h.state().highlighted(), Some(2));
}

#[test]
fn the_pointer_over_a_link_is_a_pointing_hand() {
    let mut h = with_links();
    let at = char_point(&h, TEXT, 4);
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        CursorIcon::PointingHand
    );
    let away = char_point(&h, TEXT, 1);
    h.event(Event::PointerMoved(away));
    h.run_steps(2);
    assert_ne!(
        h.output().platform_output.cursor_icon,
        CursorIcon::PointingHand
    );
}

#[test]
fn the_focused_link_of_the_highlighted_comment_is_outlined() {
    let mut h = with_links();
    let first = char_point(&h, TEXT, 4);
    let second = char_point(&h, TEXT, 11);
    let around = |h: &App, p: Pos2| outlines(h).into_iter().any(|r| r.contains(p));
    assert!(around(&h, first), "the first link is focused by default");
    assert!(!around(&h, second));
    press(&mut h, Key::Tab);
    let first = char_point(&h, TEXT, 4);
    let second = char_point(&h, TEXT, 11);
    assert!(around(&h, second), "Tab moves the focus to the second link");
    assert!(!around(&h, first));
}

#[test]
fn enter_and_tab_follow_links_in_the_app() {
    let mut h = with_links();
    press(&mut h, Key::Tab);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().highlighted(), Some(2));
    assert_eq!(h.state().mode(), acas_commands::Mode::Home);
}
