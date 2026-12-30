//! The help pane: `F1`, `?` and
//! Help ▸ Input syntax show their page in a pane placed like the plot pane — Beside the entry
//! list, or Under it when the plot pane is Under — taking the plot pane's place while it is
//! open; `Esc` closes it and the plot pane comes back. The arrows and `PgUp`/`PgDn` scroll
//! it, and a rebind in the key map shows on the key pages.

mod common;
use common::*;

use std::fs;

use acas_app::app::AkinoApp;
use acas_app::config::{ConfigDir, KEYMAP};
use acas_commands::Mode;
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;

fn f1(h: &mut App) {
    press_mods(h, Key::F1, Modifiers::NONE);
    h.run_steps(3);
}

#[test]
fn f1_shows_the_home_keys_beside_the_entries() {
    let mut h = app();
    f1(&mut h);
    assert_eq!(h.state().mode(), Mode::Help);
    assert!(h.query_by_label("Keys in HOME mode").is_some());
    assert!(h.query_by_label("Context help").is_some());
    let rect = h.state().help_rect().expect("the help pane is shown");
    // Beside: the right part of the 900-point-wide window, the full height between the panels.
    assert!(rect.min.x > 300.0 && rect.max.x > 850.0, "{rect:?}");
    assert!(rect.height() > 300.0, "{rect:?}");
}

#[test]
fn f1_in_author_mode_also_lists_how_to_define_the_reserved_names_and_the_functions() {
    let mut h = app();
    letter(&mut h, 'a');
    h.run_steps(2);
    assert_eq!(h.state().mode(), Mode::Author);
    f1(&mut h);
    assert!(h.query_by_label("Keys in AUTHOR mode").is_some());
    // The key rows first, then the define/declare examples, the reserved names and the functions.
    assert!(h.query_by_label("Accept").is_some());
    assert!(
        h.query_by_label(&acas_expr::names::CONSTANTS.join(", "))
            .is_some()
    );
    // Both reserved rows say so: the constants and the built-in function words.
    assert!(h.query_all_by_label_contains("reserved").count() >= 2);
    assert!(h.query_by_label("a := 2").is_some());
    assert!(h.query_by_label("f(x) := x^2").is_some());
    assert!(h.query_by_label("x :∈ Real").is_some());
    assert!(h.query_by_label("Built-in functions").is_some());
    assert!(h.query_by_label("gcd(a, b, …)").is_some());
}

#[test]
fn f6_for_the_plot_pane_is_on_the_home_and_plot_key_pages() {
    // The help pages are built from the registry, so the new binding shows
    // next to "Show/hide plot pane" in both modes.
    let mut h = app();
    f1(&mut h);
    let row = h.get_by_label("Show/hide plot pane").rect();
    let keys = h.get_by_label("F6").rect();
    assert!(
        (keys.center().y - row.center().y).abs() < 4.0,
        "{keys:?} {row:?}"
    );
    press(&mut h, Key::Escape);
    h.run_steps(2);
    author(&mut h, "x^2");
    letter(&mut h, 'p');
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Plot);
    f1(&mut h);
    assert!(h.query_by_label("Keys in PLOT mode").is_some());
    let row = h.get_by_label("Show/hide plot pane").rect();
    let keys = h.get_by_label("F6").rect();
    assert!(
        (keys.center().y - row.center().y).abs() < 4.0,
        "{keys:?} {row:?}"
    );
}

#[test]
fn esc_closes_the_pane() {
    let mut h = app();
    f1(&mut h);
    press(&mut h, Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().help_rect(), None);
    assert!(h.query_by_label("Keys in HOME mode").is_none());
}

#[test]
fn question_mark_lists_every_mode() {
    let mut h = app();
    tap(&mut h, Key::Questionmark, Some("?"));
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Help);
    assert!(h.query_by_label("Keys").is_some());
    for heading in ["HOME", "SELECT", "AUTHOR", "PLOT", "PALETTE", "HELP"] {
        assert!(h.query_by_label(heading).is_some(), "{heading}");
    }
}

#[test]
fn the_help_menu_shows_the_syntax_page() {
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'i');
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Help);
    assert!(h.query_by_label("Input syntax").is_some());
    assert!(h.query_by_label("2(x+1)").is_some());
}

#[test]
fn the_help_menu_shows_the_functions_page() {
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'f');
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Help);
    assert!(h.query_by_label("Functions").is_some());
    assert!(h.query_by_label("sin(x)").is_some());
}

#[test]
fn the_help_menu_shows_the_library_page() {
    // Help's Library item takes the first free letter, L.
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'l');
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Help);
    assert!(h.query_by_label("Geometry ▸ Points and lines").is_some());
    assert!(h.query_by_label("distance(p, q)").is_some());
    let description = "Distances, slopes, lines and angles between points given as [x, y].";
    assert!(h.query_by_label(description).is_some());
}

#[test]
fn a_rebind_shows_on_the_key_page() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(KEYMAP), r#""algebra.simplify" = "Y""#).unwrap();
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path())),
    );
    f1(&mut h);
    let simplify = h.get_by_label("Simplify").rect();
    // The row's keys column holds Y, on the same line as the name.
    let keys = h.get_by_label("Y").rect();
    assert!(
        (keys.center().y - simplify.center().y).abs() < 4.0,
        "{keys:?} {simplify:?}"
    );
}

#[test]
fn the_keys_scroll_the_pane() {
    let mut h = app();
    tap(&mut h, Key::Questionmark, Some("?"));
    h.run_steps(3);
    assert_eq!(h.state().help_offset(), 0.0);
    press(&mut h, Key::ArrowDown);
    h.run_steps(3);
    let line = h.state().help_offset();
    assert!(line > 0.0, "{line}");
    press(&mut h, Key::PageDown);
    h.run_steps(3);
    let page = h.state().help_offset();
    assert!(page > line + 100.0, "{line} {page}");
    press(&mut h, Key::PageUp);
    press(&mut h, Key::ArrowUp);
    h.run_steps(3);
    assert_eq!(h.state().help_offset(), 0.0);
}

#[test]
fn the_help_pane_takes_the_plot_panes_place_while_open() {
    let mut h = app();
    author(&mut h, "x^2");
    letter(&mut h, 'p');
    h.run_steps(3);
    let plot = h.state().plot_rect().expect("the plot pane is shown");
    f1(&mut h);
    assert!(h.query_by_label("Keys in PLOT mode").is_some());
    assert_eq!(h.state().plot_rect(), None);
    let help = h.state().help_rect().expect("the help pane is shown");
    assert!(help.contains(plot.center()), "{help:?} {plot:?}");
    press(&mut h, Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Plot);
    assert_eq!(h.state().help_rect(), None);
    assert!(h.state().plot_rect().is_some());
}

// ---------------------------------------------------------------- layout

/// Drags the pointer from `from` to `to` with the primary button held.
fn drag(h: &mut App, from: eframe::egui::Pos2, to: eframe::egui::Pos2) {
    use eframe::egui::{Event, PointerButton};
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
    for i in 1..=10 {
        h.event(Event::PointerMoved(from + (to - from) * (i as f32 / 10.0)));
        h.run_steps(1);
    }
    h.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
}

#[test]
fn a_description_wraps_at_words_under_its_command() {
    // The description column is not squeezed to a few letters a line.
    let mut h = app();
    f1(&mut h);
    let name = h.get_by_label("Insert entry").rect();
    let description = h
        .get_by_label("Insert the highlighted entry into the author line.")
        .rect();
    assert!(description.width() > 200.0, "{description:?}");
    // Under the name, starting where it starts.
    assert!(
        description.min.y >= name.max.y - 1.0,
        "{name:?} {description:?}"
    );
    assert!(
        (description.min.x - name.min.x).abs() < 1.0,
        "{name:?} {description:?}"
    );
}

/// The two labels take the same number of lines.
fn assert_same_height(h: &App, short: &str, long: &str) {
    let short = h.get_by_label(short).rect();
    let long = h.get_by_label(long).rect();
    assert!(
        (long.height() - short.height()).abs() < 1.0,
        "{short:?} {long:?}"
    );
}

#[test]
fn a_library_signature_stays_on_one_line() {
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'l');
    h.run_steps(3);
    assert_same_height(&h, "slope(p, q)", "distance_line(p, a, b, c)");
}

#[test]
fn a_function_signature_stays_on_one_line() {
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'f');
    h.run_steps(3);
    // One line, and two lines of one signature each.
    for (short, long) in [
        ("chi(a, x, b)", "piecewise(v, c, …)"),
        (
            "diff(f, x)\ndiff(f, x, n)",
            "solve(eq, x)\nsolve([eq1, eq2], [x, y])",
        ),
    ] {
        assert_same_height(&h, short, long);
    }
}

#[test]
fn dragging_the_edge_resizes_the_pane() {
    // The pane keeps its width when its edge is dragged.
    let mut h = app();
    f1(&mut h);
    let before = h.state().help_rect().expect("shown");
    let edge = eframe::egui::pos2(before.min.x, before.center().y);
    drag(&mut h, edge, edge - eframe::egui::vec2(200.0, 0.0));
    let after = h.state().help_rect().expect("shown");
    assert!(after.min.x < before.min.x - 150.0, "{before:?} {after:?}");
    assert!(after.max.x > 850.0, "{after:?}");
    // The content follows: a description now wraps to the wider pane.
    let description = h
        .get_by_label("Insert the highlighted entry into the author line.")
        .rect();
    assert!(
        description.max.x > after.min.x + 300.0,
        "{after:?} {description:?}"
    );
}

#[test]
fn no_help_text_runs_under_the_scroll_bar() {
    // Keys, syntax, functions and library.
    for page in [None, Some('i'), Some('f'), Some('l')] {
        let mut h = app();
        match page {
            None => f1(&mut h),
            Some(item) => {
                alt_letter(&mut h, 'h');
                letter(&mut h, item);
                h.run_steps(3);
            }
        }
        let pane = h.state().help_rect().expect("the help pane is shown");
        // The panel's margin, then the widest the bar gets.
        let limit = pane.max.x - 8.0 - 10.0;
        let widest = h
            .query_all_by_role(Role::Label)
            .map(|label| label.rect())
            .filter(|rect| rect.min.x > pane.min.x)
            .map(|rect| rect.max.x)
            .fold(0.0_f32, f32::max);
        assert!(widest > pane.min.x, "{page:?}: no text in the pane");
        assert!(widest <= limit + 0.5, "{page:?}: {widest} past {limit}");
    }
}

#[test]
fn the_syntax_page_shows_no_rule_ids() {
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'i');
    h.run_steps(3);
    assert!(h.query_by_label("An integer.").is_some());
    for id in ["L2", "L2a", "N3"] {
        assert_eq!(h.query_all_by_label(id).count(), 0, "{id}");
    }
}

#[test]
fn a_typed_example_of_the_syntax_page_stays_on_one_line() {
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'i');
    h.run_steps(3);
    assert_same_height(&h, "123", "vector(k^2, k, 1, 5)");
}
