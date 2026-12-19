//! The demo chooser and playback panel: Help ▸ Demos… opens the chooser over the entries;
//! `↑`/`↓` move the selection, `Enter` starts the chosen demo, a click on a row picks and
//! starts it; the playback panel shows the title, `Step n of N` and the step's explanation,
//! with Next, All and Stop buttons that run the same commands as the keys; `Esc` stops, the
//! menu opens by keyboard during playback, and Demos… is greyed while a demo is active.

mod common;
use common::*;

use acas_commands::{DemoStatus, Mode};
use eframe::egui::{Key, Shape};
use egui_kittest::kittest::Queryable;

/// Every text drawn in the last frame, joined.
fn all_text(h: &App) -> String {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Help ▸ Demos… by its mnemonics.
fn open_chooser(h: &mut App) {
    alt_letter(h, 'h');
    letter(h, 'd');
}

#[test]
fn help_demos_opens_the_chooser() {
    let mut h = app();
    open_chooser(&mut h);
    assert_eq!(h.state().mode(), Mode::Demo);
    assert!(matches!(h.state().demo(), DemoStatus::Choosing(_)));
    let text = all_text(&h);
    assert!(text.contains("Algebra"), "{text}");
    assert!(text.contains("3 steps"), "{text}");
}

#[test]
fn the_chooser_escape_closes_back_to_home() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Escape);
    assert!(matches!(h.state().demo(), DemoStatus::Inactive));
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn the_chooser_enter_starts_the_demo() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Enter);
    assert!(matches!(h.state().demo(), DemoStatus::Playing(_)));
    assert_eq!(h.state().mode(), Mode::Demo);
    assert_eq!(
        h.state().session().entries().len(),
        1,
        "the definition step appended"
    );
}

#[test]
fn a_click_on_a_chooser_row_starts_that_demo() {
    let mut h = app();
    open_chooser(&mut h);
    h.get_by_label("Algebra · 3 steps").click();
    h.run_steps(3);
    assert!(matches!(h.state().demo(), DemoStatus::Playing(_)));
}

#[test]
fn the_playback_panel_shows_the_step_and_its_explanation() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Enter);
    let text = all_text(&h);
    assert!(text.contains("Step 1 of 3"), "{text}");
    assert!(text.contains("Entering a definition alone"), "{text}");
}

#[test]
fn the_next_key_advances_and_the_panel_follows() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Enter);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().session().entries().len(), 3);
    let text = all_text(&h);
    assert!(text.contains("Step 2 of 3"), "{text}");
}

#[test]
fn the_all_key_runs_the_demo_to_the_end() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Enter);
    letter(&mut h, 'a');
    assert!(matches!(h.state().demo(), DemoStatus::Inactive));
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().status_text(), "Demo finished");
    assert_eq!(h.state().session().entries().len(), 5);
}

#[test]
fn the_escape_key_stops_the_playback() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Enter);
    press(&mut h, Key::Escape);
    assert!(matches!(h.state().demo(), DemoStatus::Inactive));
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().status_text(), "Demo stopped");
    assert_eq!(h.state().session().entries().len(), 1, "the entries remain");
}

#[test]
fn the_panel_buttons_run_the_same_commands() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Enter);
    h.get_by_label("Next").click();
    h.run_steps(3);
    settle(&mut h);
    assert_eq!(h.state().session().entries().len(), 3);
    h.get_by_label("Stop").click();
    h.run_steps(3);
    assert!(matches!(h.state().demo(), DemoStatus::Inactive));
}

#[test]
fn demos_is_greyed_while_a_demo_is_active() {
    let mut h = app();
    open_chooser(&mut h);
    press(&mut h, Key::Enter);
    // The menu opens by keyboard during playback, but its Demos… mnemonic does nothing.
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode(), Mode::Menu);
    letter(&mut h, 'd');
    assert_eq!(h.state().mode(), Mode::Menu, "the menu stays open");
    assert!(
        matches!(h.state().demo(), DemoStatus::Playing(_)),
        "no second chooser opens"
    );
}
