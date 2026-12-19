//! The demo playback: Help ▸ Demos lists the catalog's demos and a pick starts one; the
//! playback panel shows the title, `Step n of N` and the step's explanation, with Next, All
//! and Stop buttons that run the same commands as the keys; `Esc` stops, the menu opens by
//! keyboard during playback, and the Demos submenu is greyed while a demo is active.

mod common;
use common::*;

use acas_commands::{Catalog, DemoStatus, Mode, StepAction};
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

/// Help ▸ Demos ▸ Algebra by its mnemonics.
fn start_algebra(h: &mut App) {
    alt_letter(h, 'h');
    letter(h, 'd');
    press(h, Key::ArrowRight);
    letter(h, 'a');
}

/// The bundled Algebra demo's step count and its entries after a full run: one input per step
/// plus one result per command step.
fn algebra_shape() -> (usize, usize) {
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    let demo = catalog
        .demos()
        .iter()
        .find(|demo| demo.id == "algebra")
        .expect("the algebra demo");
    let commands = demo
        .steps
        .iter()
        .filter(|step| matches!(step.action, StepAction::Command(_)))
        .count();
    (demo.steps.len(), demo.steps.len() + commands)
}

#[test]
fn help_demos_submenu_starts_the_demo() {
    let mut h = app();
    start_algebra(&mut h);
    assert!(matches!(h.state().demo(), DemoStatus::Playing(_)));
    assert_eq!(h.state().mode(), Mode::Demo);
    assert_eq!(
        h.state().session().entries().len(),
        1,
        "the definition step appended"
    );
}

#[test]
fn a_demo_by_arrows_and_enter() {
    // Alt+H, D focuses Demos, → opens its submenu, Enter picks the focused value.
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'd');
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::Enter);
    assert!(matches!(h.state().demo(), DemoStatus::Playing(_)));
    assert_eq!(h.state().mode(), Mode::Demo);
}

#[test]
fn the_submenu_escape_closes_back_to_home() {
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'd');
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Menu, "Esc closes the submenu only");
    assert!(matches!(h.state().demo(), DemoStatus::Inactive));
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn the_playback_panel_shows_the_step_and_its_explanation() {
    let mut h = app();
    start_algebra(&mut h);
    let text = all_text(&h);
    let (steps, _) = algebra_shape();
    assert!(text.contains(&format!("Step 1 of {steps}")), "{text}");
    assert!(text.contains("Entering a definition alone"), "{text}");
}

#[test]
fn the_next_key_advances_and_the_panel_follows() {
    let mut h = app();
    start_algebra(&mut h);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().session().entries().len(), 3);
    let text = all_text(&h);
    let (steps, _) = algebra_shape();
    assert!(text.contains(&format!("Step 2 of {steps}")), "{text}");
}

#[test]
fn the_all_key_runs_the_demo_to_the_end() {
    let mut h = app();
    start_algebra(&mut h);
    letter(&mut h, 'a');
    settle(&mut h);
    assert!(matches!(h.state().demo(), DemoStatus::Inactive));
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().status_text(), "Demo finished");
    let (_, entries) = algebra_shape();
    assert_eq!(h.state().session().entries().len(), entries);
}

#[test]
fn the_escape_key_stops_the_playback() {
    let mut h = app();
    start_algebra(&mut h);
    press(&mut h, Key::Escape);
    assert!(matches!(h.state().demo(), DemoStatus::Inactive));
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().status_text(), "Demo stopped");
    assert_eq!(h.state().session().entries().len(), 1, "the entries remain");
}

#[test]
fn the_panel_buttons_run_the_same_commands() {
    let mut h = app();
    start_algebra(&mut h);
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
    start_algebra(&mut h);
    // The menu opens by keyboard during playback, but the Demos mnemonic does nothing.
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode(), Mode::Menu);
    letter(&mut h, 'd');
    assert_eq!(h.state().mode(), Mode::Menu, "the menu stays open");
    assert!(
        matches!(h.state().demo(), DemoStatus::Playing(_)),
        "no second demo starts"
    );
}
