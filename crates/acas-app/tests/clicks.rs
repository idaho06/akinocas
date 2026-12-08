//! The owner's P6.4 live-check follow-ups in the app (implementation-plan P9.7): a click on an
//! entry highlights it, a click on the author line enters Author mode, `Ctrl` + mouse wheel
//! zooms the math, the author line's hint shows only in Author mode, and the palette scrolls to
//! keep the chosen row visible.

mod common;
use common::*;

use acas_commands::{Mode, Registry};
use eframe::egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Shape,
    TouchPhase, accesskit::Role, vec2,
};
use egui_kittest::kittest::Queryable;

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

/// The texts painted in the last frame.
fn painted_text(h: &App) -> String {
    shapes(h)
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn author_line(h: &App) -> Pos2 {
    h.get_by_role(Role::TextInput).rect().center()
}

// ---------------------------------------------------------------- clicks

#[test]
fn a_click_on_an_entry_highlights_it() {
    let mut h = app();
    for text in ["1", "2", "3"] {
        author(&mut h, text);
    }
    assert_eq!(h.state().highlighted(), Some(3));
    let first = h.get_by_label_contains("#1:").rect().center();
    click(&mut h, first);
    assert_eq!(h.state().highlighted(), Some(1));
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn a_click_on_an_entry_leaves_select() {
    let mut h = app();
    author(&mut h, "x + 1");
    author(&mut h, "2");
    // → starts Select on the highlighted #2.
    press(&mut h, Key::ArrowRight);
    assert_eq!(h.state().mode(), Mode::Select);
    let first = h.get_by_label_contains("#1:").rect().center();
    click(&mut h, first);
    assert_eq!(h.state().highlighted(), Some(1));
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn a_click_on_the_author_line_enters_author_mode() {
    let mut h = app();
    author(&mut h, "1");
    assert_eq!(h.state().mode(), Mode::Home);
    let line = author_line(&h);
    click(&mut h, line);
    assert_eq!(h.state().mode(), Mode::Author);
    // From the plot pane too.
    press(&mut h, Key::Escape);
    letter(&mut h, 'p');
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Plot);
    let line = author_line(&h);
    click(&mut h, line);
    assert_eq!(h.state().mode(), Mode::Author);
}

// ---------------------------------------------------------------- Ctrl + wheel

#[test]
fn ctrl_and_the_mouse_wheel_zoom_the_math() {
    let mut h = app();
    author(&mut h, "x^2");
    let base = h.state().math_size();
    let over = h.get_by_label_contains("#1:").rect().center();
    h.event(Event::PointerMoved(over));
    let wheel = |dy: f32| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0.0, dy),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::CTRL,
    };
    h.event(wheel(1.0));
    h.run_steps(3);
    assert!(h.state().math_size() > base, "{base}");
    h.event(wheel(-1.0));
    h.event(wheel(-1.0));
    h.run_steps(3);
    assert!(h.state().math_size() < base, "{base}");
}

// ---------------------------------------------------------------- the author hint

#[test]
fn the_author_hint_shows_only_in_author_mode() {
    let mut h = app();
    h.run_steps(2);
    assert!(!painted_text(&h).contains("Enter: append"));
    letter(&mut h, 'a');
    h.run_steps(2);
    assert_eq!(h.state().mode(), Mode::Author);
    assert!(painted_text(&h).contains("Enter: append"));
}

// ---------------------------------------------------------------- the palette

#[test]
fn the_palette_scrolls_to_the_chosen_row() {
    let mut h = app();
    press_mods(&mut h, Key::P, Modifiers::CTRL);
    h.run_steps(2);
    let registry = Registry::builtin();
    let matches = registry.palette_matches("", Mode::Home);
    assert!(matches.len() > 25, "{}", matches.len());
    for _ in 0..24 {
        press(&mut h, Key::ArrowDown);
    }
    h.run_steps(3);
    let chosen = &matches[24].name;
    let row = h
        .query_by_label(chosen)
        .unwrap_or_else(|| panic!("the chosen row {chosen} is drawn"))
        .rect();
    assert!(row.min.y >= 0.0 && row.max.y <= 600.0, "{chosen}: {row:?}");
}
