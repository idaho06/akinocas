//! The menu bar: egui's built-in menus, opened and driven by our keyboard layer — `F10` and
//! `Alt` alone toggle it, `Alt+letter` opens a menu, egui's `↓`/`Enter` and our mnemonics run an
//! item, `Esc` closes. Commands not available yet are greyed. The app's mode follows the popup
//! both ways: a click outside closes the menu and the mode; a click on a title opens it.

mod common;
use common::*;

use acas_app::app::AkinoApp;
use acas_commands::{DemoStatus, Library, Mode, Registry};
use acas_session::{AngleUnit, Body, Domain};
use eframe::egui::{Event, Key, Modifiers, PointerButton, pos2};
use egui_kittest::kittest::Queryable;

/// The menus, in bar order.
const FILE: usize = 0;
const ALGEBRA: usize = 3;
const CALCULUS: usize = 4;
const VIEW: usize = 2;
const DECLARE: usize = 6;
const SESSION: usize = 8;
const LIBRARY: usize = 9;
const HELP: usize = 10;

fn open_menu(h: &App) -> Option<usize> {
    h.state().open_menu(&h.ctx)
}

fn key_event(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    }
}

/// `Alt` pressed and released alone.
fn alt_alone(h: &mut App) {
    h.event(key_event(Key::AltLeft, true, Modifiers::ALT));
    h.event(key_event(Key::AltLeft, false, Modifiers::NONE));
    h.run_steps(3);
}

/// A primary click at `(x, y)`.
fn click_at(h: &mut App, x: f32, y: f32) {
    let pos = pos2(x, y);
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
}

// ---------------------------------------------------------------- the bar

#[test]
fn the_bar_shows_every_menu() {
    let h = app();
    for title in [
        "File", "Edit", "View", "Algebra", "Calculus", "Matrix", "Declare", "Plot", "Session",
        "Library", "Help",
    ] {
        assert!(h.query_by_label(title).is_some(), "{title}");
    }
}

#[test]
fn f10_opens_the_first_menu_and_f10_closes_it() {
    let mut h = app();
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode(), Mode::Menu);
    assert_eq!(open_menu(&h), Some(FILE));
    press(&mut h, Key::F10);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(open_menu(&h), None);
}

#[test]
fn alt_alone_toggles_the_bar() {
    let mut h = app();
    alt_alone(&mut h);
    assert_eq!(open_menu(&h), Some(FILE));
    assert_eq!(h.state().mode(), Mode::Menu);
    alt_alone(&mut h);
    assert_eq!(open_menu(&h), None);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn alt_letter_opens_that_menu() {
    let mut h = app();
    alt_letter(&mut h, 'c');
    assert_eq!(open_menu(&h), Some(CALCULUS));
    assert_eq!(h.state().mode(), Mode::Menu);
}

#[test]
fn esc_closes_the_menu() {
    let mut h = app();
    press(&mut h, Key::F10);
    press(&mut h, Key::Escape);
    assert_eq!(open_menu(&h), None);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn a_menu_opened_from_select_returns_to_select() {
    let mut h = app();
    author(&mut h, "a+b");
    press(&mut h, Key::ArrowRight);
    assert_eq!(h.state().mode(), Mode::Select);
    press(&mut h, Key::F10);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Select);
}

#[test]
fn letters_do_not_run_commands_while_the_menu_is_open() {
    let mut h = app();
    author(&mut h, "x");
    alt_letter(&mut h, 'h'); // Help: Demos, Key reference, Input syntax, Functions, About
    letter(&mut h, 'z');
    assert_eq!(
        h.state().mode(),
        Mode::Menu,
        "z is no Help mnemonic and runs nothing"
    );
    assert_eq!(h.state().session().entries().len(), 1);
}

// ---------------------------------------------------------------- running an item

#[test]
fn a_mnemonic_runs_the_item_and_closes_the_menu() {
    // Alt+A, L: Algebra ▸ soLve opens Solve's form.
    let mut h = app();
    author(&mut h, "x^2 = 4");
    alt_letter(&mut h, 'a');
    assert_eq!(open_menu(&h), Some(ALGEBRA));
    letter(&mut h, 'l');
    assert_eq!(open_menu(&h), None);
    assert_eq!(h.state().mode(), Mode::Form);
    assert_eq!(
        h.state().form().map(|f| f.command.as_str().to_string()),
        Some("algebra.solve".to_string())
    );
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().session().entries().len(), 3, "x = 2 and x = -2");
}

#[test]
fn built_in_arrows_and_enter_run_an_item() {
    // Alt+A opens Algebra with its first item focused: ↓ Expand, Enter.
    let mut h = app();
    author(&mut h, "(a+b)^2");
    alt_letter(&mut h, 'a');
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(open_menu(&h), None);
    assert_eq!(
        h.state().form().map(|f| f.command.as_str().to_string()),
        Some("algebra.expand".to_string())
    );
}

#[test]
fn an_app_command_from_the_menu_runs_at_once() {
    // Session ▸ … is c2; Help ▸ About shows on the status line.
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'a');
    assert_eq!(h.state().mode(), Mode::Home);
    assert!(h.state().status_text().starts_with("AkinoCAS "));
}

#[test]
fn a_greyed_item_does_nothing() {
    // Algebra ▸ Check greyed (its command unavailable): its mnemonic
    // does nothing and the menu stays open.
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_unavailable(&["algebra.check"]),
    );
    author(&mut h, "x = 1");
    alt_letter(&mut h, 'a');
    letter(&mut h, 'k');
    assert_eq!(open_menu(&h), Some(ALGEBRA));
    assert_eq!(h.state().mode(), Mode::Menu);
    assert_eq!(h.state().session().entries().len(), 1);
}

// ---------------------------------------------------------------- the mouse

#[test]
fn a_click_outside_closes_the_menu_and_the_mode() {
    let mut h = app();
    author(&mut h, "x");
    press(&mut h, Key::F10);
    click_at(&mut h, 450.0, 300.0);
    assert_eq!(open_menu(&h), None);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn a_click_on_a_title_opens_its_menu_in_menu_mode() {
    let mut h = app();
    author(&mut h, "x");
    h.get_by_label("Algebra").click();
    h.run_steps(3);
    assert_eq!(open_menu(&h), Some(ALGEBRA));
    assert_eq!(h.state().mode(), Mode::Menu);
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
}

// ---------------------------------------------------------------- between menus

#[test]
fn arrows_move_between_menus_and_wrap() {
    let mut h = app();
    press(&mut h, Key::F10);
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowRight);
    assert_eq!(open_menu(&h), Some(VIEW));
    for _ in 0..3 {
        press(&mut h, Key::ArrowLeft);
    }
    assert_eq!(open_menu(&h), Some(HELP), "← from File wraps to Help");
    // Help's first item is the Demos submenu button: → on a focused submenu button opens the
    // submenu rather than switching menus, so ↓ moves past it first, and → then wraps.
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::ArrowRight);
    assert_eq!(open_menu(&h), Some(FILE), "→ from Help wraps to File");
    assert_eq!(h.state().mode(), Mode::Menu);
}

#[test]
fn alt_letter_in_an_open_menu_switches_menus() {
    let mut h = app();
    press(&mut h, Key::F10);
    alt_letter(&mut h, 'c');
    assert_eq!(open_menu(&h), Some(CALCULUS));
    alt_letter(&mut h, 'd');
    assert_eq!(open_menu(&h), Some(DECLARE));
    assert_eq!(h.state().mode(), Mode::Menu);
}

// ---------------------------------------------------------------- Session submenus (c2)

#[test]
fn a_session_value_by_mnemonics() {
    // Alt+S, A focuses Angles, → opens its submenu, D picks Degrees.
    let mut h = app();
    alt_letter(&mut h, 's');
    assert_eq!(open_menu(&h), Some(SESSION));
    letter(&mut h, 'a');
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 'd');
    assert_eq!(h.state().session().settings().angle_unit, AngleUnit::Degree);
    assert_eq!(open_menu(&h), None);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn a_session_value_by_arrows_and_enter() {
    // Alt+S, D focuses Domain, → opens its submenu, ↓ to Complex, Enter.
    let mut h = app();
    alt_letter(&mut h, 's');
    letter(&mut h, 'd');
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().session().settings().domain, Domain::Complex);
    assert_eq!(open_menu(&h), None);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn esc_in_a_submenu_goes_back_one_level() {
    // Esc closes the submenu only; a second Esc closes the menu.
    let mut h = app();
    alt_letter(&mut h, 's');
    letter(&mut h, 'a');
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::Escape);
    assert_eq!(open_menu(&h), Some(SESSION));
    assert_eq!(h.state().mode(), Mode::Menu);
    assert_eq!(h.state().session().settings().angle_unit, AngleUnit::Radian);
    press(&mut h, Key::Escape);
    assert_eq!(open_menu(&h), None);
    assert_eq!(h.state().mode(), Mode::Home);
}

// ---------------------------------------------------------------- the keys next to the items

/// Every text drawn in the last frame.
fn texts(h: &App) -> Vec<String> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            eframe::egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_item_shows_its_key() {
    // The item's key binding is shown next to it.
    let mut h = app();
    alt_letter(&mut h, 'c');
    let shown = texts(&h);
    for keys in ["C D", "C I", "C P"] {
        assert!(shown.iter().any(|t| t == keys), "{keys} in {shown:?}");
    }
    alt_letter(&mut h, 'f');
    let shown = texts(&h);
    assert!(shown.iter().any(|t| t == "Ctrl+Q"), "{shown:?}");
}

// ---------------------------------------------------------------- the Library

/// The comment entries of the session: each load starts with its topic's title.
fn comments(h: &App) -> Vec<String> {
    h.state()
        .session()
        .entries()
        .iter()
        .filter_map(|entry| match &entry.body {
            Body::Comment(text) => Some(text.clone()),
            Body::Expr(_) => None,
        })
        .collect()
}

/// The letter of each value of a submenu: its label's first letter not yet taken.
fn value_letters<'a>(labels: impl Iterator<Item = &'a str>) -> Vec<char> {
    let mut used = Vec::new();
    for label in labels {
        let letter = label
            .to_lowercase()
            .chars()
            .find(|c| c.is_ascii_alphabetic() && !used.contains(c));
        used.push(letter.unwrap_or_else(|| panic!("no free letter in {label}")));
    }
    used
}

#[test]
fn every_library_topic_is_reachable_by_its_letters() {
    let library = Library::embedded().expect("the embedded catalog decodes");
    let areas = Registry::builtin().menus()[LIBRARY].items.clone();
    assert_eq!(areas.len(), library.areas().len());
    for area in areas {
        let letters = value_letters(area.values.iter().map(|(label, _)| label.as_str()));
        for ((title, _), pick) in area.values.iter().zip(letters) {
            let mut h = app();
            alt_letter(&mut h, 'l');
            assert_eq!(open_menu(&h), Some(LIBRARY));
            letter(&mut h, area.mnemonic);
            press(&mut h, Key::ArrowRight);
            letter(&mut h, pick);
            assert_eq!(open_menu(&h), None, "{title}");
            assert_eq!(h.state().mode(), Mode::Home, "{title}");
            let header = format!("## {title}");
            assert_eq!(comments(&h).first(), Some(&header), "{title}");
        }
    }
}

#[test]
fn a_topic_by_arrows_and_enter() {
    let mut h = app();
    alt_letter(&mut h, 'l');
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(open_menu(&h), None);
    assert_eq!(
        comments(&h).first().map(String::as_str),
        Some("## Triangles")
    );
}

#[test]
fn the_library_is_greyed_while_a_demo_plays() {
    // Alt+H, D focuses Demos, → opens its submenu, Enter starts the focused demo.
    let mut h = app();
    alt_letter(&mut h, 'h');
    letter(&mut h, 'd');
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::Enter);
    assert!(matches!(h.state().demo(), DemoStatus::Playing(_)));
    let entries = h.state().session().entries().len();
    alt_letter(&mut h, 'l');
    letter(&mut h, 'g');
    press(&mut h, Key::ArrowRight);
    letter(&mut h, 't');
    assert_eq!(h.state().session().entries().len(), entries);
    assert!(matches!(h.state().demo(), DemoStatus::Playing(_)));
}

// ---------------------------------------------------------------- Copy entry

#[test]
fn copy_entry_follows_the_saved_preference() {
    let mut h = app();
    alt_letter(&mut h, 'e');
    assert!(texts(&h).iter().any(|t| t == "Copy entry as LaTeX"));
    press(&mut h, Key::Escape);
    // The preferences form from the palette; four steps back from its first field is the
    // copy format, where M picks MathML.
    press_mods(&mut h, Key::P, Modifiers::COMMAND);
    type_text(&mut h, "Preferences");
    press(&mut h, Key::Enter);
    for _ in 0..4 {
        press_mods(&mut h, Key::Tab, Modifiers::SHIFT);
    }
    letter(&mut h, 'm');
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Home);
    alt_letter(&mut h, 'e');
    let shown = texts(&h);
    assert!(
        shown.iter().any(|t| t == "Copy entry as MathML"),
        "{shown:?}"
    );
}
