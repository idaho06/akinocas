//! The help pane (implementation-plan P9.1b; ADR 0021 §9, ADR 0031 §4–§5): `F1`, `?` and
//! Help ▸ Input syntax show their page in a pane placed like the plot pane — Beside the entry
//! list, or Under it when the plot pane is Under — taking the plot pane's place while it is
//! open (P); `Esc` closes it and the plot pane comes back. The arrows and `PgUp`/`PgDn` scroll
//! it, and a `keymap.toml` rebind shows on the key pages.

mod common;
use common::*;

use std::fs;

use acas_app::app::AkinoApp;
use acas_app::config::{ConfigDir, KEYMAP};
use acas_commands::Mode;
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
