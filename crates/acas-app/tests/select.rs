//! Select mode in the window (implementation-plan P6.1c): the keys reach the select commands, the
//! selected part is drawn with the selection background — in Select mode only the part, not the
//! whole row, as Derive did (derive-reference §2d) — a command on the part appends the rewritten
//! entry, and a part far to the right is scrolled into view.

mod common;
use common::*;

use acas_commands::Mode;
use acas_expr::build::*;
use eframe::egui::{Key, Rect, Shape};

/// The rects of the last frame filled with the selection background colour.
fn selection_rects(h: &App) -> Vec<Rect> {
    let fill = h.ctx.global_style().visuals.selection.bg_fill;
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) if r.fill == fill => Some(r.rect),
            _ => None,
        })
        .collect()
}

/// The one selection-coloured rect of the last frame.
fn the_selection_rect(h: &App) -> Rect {
    match <[Rect; 1]>::try_from(selection_rects(h)) {
        Ok([rect]) => rect,
        Err(rects) => panic!("expected one selection rect: {rects:?}"),
    }
}

#[test]
fn right_enters_select_mode() {
    let mut h = app();
    author(&mut h, "(a+b)^2 + c");
    press(&mut h, Key::ArrowRight);
    assert_eq!(h.state().mode(), Mode::Select);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn in_select_mode_only_the_part_is_highlighted() {
    let mut h = app();
    author(&mut h, "x + (a+b+c+d+e+f+g)^2");
    let row = the_selection_rect(&h);
    press(&mut h, Key::ArrowRight);
    let part = the_selection_rect(&h);
    assert!(
        part.width() < row.width() / 2.0,
        "the part {part:?} should be narrower than the row {row:?}"
    );
}

#[test]
fn moving_the_selection_moves_the_highlight() {
    let mut h = app();
    author(&mut h, "(a+b)^2 + c");
    press(&mut h, Key::ArrowRight);
    let first = the_selection_rect(&h);
    press(&mut h, Key::ArrowRight);
    let second = the_selection_rect(&h);
    assert!(second.left() > first.right(), "{second:?} after {first:?}");
}

#[test]
fn s_on_a_part_appends_the_rewritten_entry() {
    let mut h = app();
    author(&mut h, "2 + 3 + (x^2-1)/(x-1)");
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::End);
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[1].expr(),
        Some(&add(vec![int(2), int(3), add(vec![sym("x"), int(1)])]))
    );
    assert_eq!(h.state().status_text(), "Simplify(#1')");
    assert_eq!(h.state().mode(), Mode::Home);
}

// ---- Author mode from Select (ADR 0034): the selection is carried into the author line --------

#[test]
fn a_in_select_enters_author_and_f3_pastes_the_selected_part() {
    let mut h = app();
    author(&mut h, "a/b");
    press(&mut h, Key::ArrowRight); // Select; the selection is the numerator `a`
    assert_eq!(h.state().mode(), Mode::Select);
    letter(&mut h, 'a'); // A: author.start, bound in Select too
    assert_eq!(h.state().mode(), Mode::Author);
    assert_eq!(h.state().author_text(), "", "no 'a' is typed");
    press(&mut h, Key::F3);
    assert_eq!(h.state().author_text(), "a");
    // While authoring, the part — not the whole row — carries the selection highlight
    // (ADR 0034): exactly one selection-coloured rect, on the `a`.
    let part = the_selection_rect(&h);
    assert!(
        part.width() < 40.0,
        "the part {part:?} is not the numerator alone"
    );
}

#[test]
fn f4_in_select_opens_author_with_the_part_in_parentheses() {
    let mut h = app();
    author(&mut h, "a/b");
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::F4);
    assert_eq!(h.state().mode(), Mode::Author);
    assert_eq!(h.state().author_text(), "(a)");
}

#[test]
fn esc_from_that_author_mode_returns_to_select_with_the_part_highlighted() {
    let mut h = app();
    author(&mut h, "a/b");
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 'a');
    assert_eq!(h.state().mode(), Mode::Author);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Select);
    let _part = the_selection_rect(&h);
}

#[test]
fn accepting_that_author_line_returns_home_and_clears_the_selection_highlight() {
    let mut h = app();
    author(&mut h, "a/b");
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 'a');
    letter(&mut h, 'c'); // types into the author line
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().session().entries().len(), 2);
    // Only the highlighted row's rect remains; the part highlight is gone.
    assert_eq!(selection_rects(&h).len(), 1);
}

#[test]
fn a_part_far_to_the_right_is_scrolled_into_view() {
    // Owner's P6.9 live check: a long entry could not be seen whole. The list scrolls sideways,
    // and selecting the last operand brings it into the window (900 points wide).
    let terms: Vec<String> = (1..=80).map(|n| n.to_string()).collect();
    let mut h = app();
    author(&mut h, &terms.join("+"));
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::End);
    h.run_steps(3);
    let part = the_selection_rect(&h);
    assert!(
        part.left() >= 0.0 && part.right() <= 900.0,
        "the last operand {part:?} is outside the window"
    );
}
