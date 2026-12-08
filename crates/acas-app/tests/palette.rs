//! The command palette's panel (implementation-plan P6.5 loop c; ADR 0027 §9, §16;
//! interaction.md §2): `Ctrl+P` opens a floating panel with a query field that holds the
//! keyboard focus; each row shows the command's name, its key and its menu path (`Calculus ▸
//! Integrate…`, P), greyed when not available yet, the chosen row marked; `↑`/`↓` move,
//! `Enter` runs the chosen row (or opens its form), `Esc` closes. Letters typed in the palette
//! go to the query, never to the commands.

mod common;
use common::*;

use acas_app::app::AkinoApp;
use acas_commands::Mode;
use eframe::egui::{Key, Modifiers, Shape};
use egui_kittest::kittest::Queryable;

/// Every text drawn in the last frame.
fn texts(h: &App) -> Vec<String> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

fn open_palette(h: &mut App) {
    press_mods(h, Key::P, Modifiers::CTRL);
}

fn query(h: &App) -> Option<String> {
    h.state().palette().map(|p| p.query.clone())
}

fn form_command(h: &App) -> Option<String> {
    h.state().form().map(|f| f.command.as_str().to_string())
}

#[test]
fn ctrl_p_opens_the_palette_and_typing_fills_its_query() {
    let mut h = app();
    open_palette(&mut h);
    assert_eq!(h.state().mode(), Mode::Palette);
    assert_eq!(query(&h).as_deref(), Some(""));
    type_text(&mut h, "int");
    assert_eq!(
        query(&h).as_deref(),
        Some("int"),
        "no letter swallowed after Ctrl+P"
    );
}

#[test]
fn letters_in_the_palette_run_no_command() {
    let mut h = app();
    author(&mut h, "x+x");
    open_palette(&mut h);
    letter(&mut h, 's');
    assert_eq!(h.state().mode(), Mode::Palette);
    assert_eq!(h.state().session().entries().len(), 1);
    assert_eq!(query(&h).as_deref(), Some("s"));
}

#[test]
fn a_row_shows_the_name_the_key_and_the_menu_path() {
    let mut h = app();
    open_palette(&mut h);
    type_text(&mut h, "integ");
    let shown = texts(&h);
    for text in ["Integrate", "C I", "Calculus ▸ Integrate…"] {
        assert!(shown.iter().any(|t| t == text), "{text} in {shown:?}");
    }
}

#[test]
fn enter_runs_the_first_match() {
    let mut h = app();
    author(&mut h, "x^2-1");
    open_palette(&mut h);
    type_text(&mut h, "fact");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().palette(), None);
    assert_eq!(h.state().mode(), Mode::Form);
    assert_eq!(form_command(&h).as_deref(), Some("algebra.factor"));
    press(&mut h, Key::Enter);
    assert_eq!(h.state().session().entries().len(), 2);
}

#[test]
fn down_then_enter_runs_the_second_match() {
    // `in`: Insert entry, Insert entry in parentheses (a Home command since ADR 0030 §1),
    // then Integrate (registry order within the prefix rank).
    let mut h = app();
    author(&mut h, "x");
    open_palette(&mut h);
    type_text(&mut h, "in");
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(form_command(&h).as_deref(), Some("calculus.integrate"));
}

#[test]
fn esc_closes_the_palette() {
    let mut h = app();
    open_palette(&mut h);
    type_text(&mut h, "fa");
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().palette(), None);
    assert!(
        !texts(&h).iter().any(|t| t == "Factor"),
        "the rows are gone"
    );
}

#[test]
fn a_greyed_row_is_refused_and_the_palette_stays_open() {
    // Check greyed as a later phase's command would be (ADR 0027 §4).
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_unavailable(&["algebra.check"]),
    );
    author(&mut h, "x = 1");
    open_palette(&mut h);
    type_text(&mut h, "check");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Palette);
    assert_eq!(h.state().status_text(), "Check: not available yet");
}

#[test]
fn a_palette_opened_from_select_returns_to_select() {
    let mut h = app();
    author(&mut h, "a+b");
    press(&mut h, Key::ArrowRight);
    assert_eq!(h.state().mode(), Mode::Select);
    open_palette(&mut h);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Select);
}

#[test]
fn a_click_on_a_row_runs_it() {
    let mut h = app();
    author(&mut h, "x^2-1");
    open_palette(&mut h);
    type_text(&mut h, "expand");
    h.get_by_label("Expand").click();
    h.run_steps(3);
    assert_eq!(h.state().palette(), None);
    assert_eq!(form_command(&h).as_deref(), Some("algebra.expand"));
}
