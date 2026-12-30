//! The app's own text in Spanish: the author line, the compute time, the demo panel, and the
//! completeness of the Spanish catalog for it.

mod common;
use common::*;

use std::fs;

use acas_app::app::AkinoApp;
use acas_app::config::{ConfigDir, PREFERENCES};
use acas_app::text;
use acas_commands::{Lang, Mode, Registry};
use eframe::egui::{Key, Shape};
use egui_kittest::kittest::Queryable;

/// Messages of the `app-` group that another crate shows.
const SHOWN_ELSEWHERE: [&str; 1] = ["app-help-keys-in-mode"];

fn spanish_app() -> App {
    let dir = tempfile::tempdir().expect("a temporary directory");
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nlanguage = \"es-ES\"\n",
    )
    .expect("the preferences file");
    harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.keep())),
    )
}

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

#[test]
fn every_message_of_the_app_has_a_spanish_entry_and_none_is_left_over() {
    for id in text::IDS {
        assert!(acas_i18n::has(Lang::Es, id), "{id}");
    }
    for id in acas_i18n::ids(Lang::Es) {
        if id.starts_with("app-") {
            assert!(
                text::IDS.contains(&id.as_str()) || SHOWN_ELSEWHERE.contains(&id.as_str()),
                "{id}"
            );
        }
    }
}

#[test]
fn the_author_line_hints_in_spanish() {
    let mut h = spanish_app();
    letter(&mut h, 'a');
    assert_eq!(h.state().mode(), Mode::Author);
    h.run_steps(3);
    let drawn = all_text(&h);
    assert!(drawn.contains("Intro: añadir · Esc: cancelar"), "{drawn}");
    assert!(h.query_by_label("Línea de autor").is_some());
}

#[test]
fn the_compute_time_is_shown_in_spanish_with_a_decimal_point() {
    let mut h = spanish_app();
    author(&mut h, "x + x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    settle(&mut h);
    h.run_steps(3);
    let drawn = all_text(&h);
    let line = drawn
        .lines()
        .find(|line| line.contains("Tiempo de cálculo: "))
        .unwrap_or_else(|| panic!("no compute time in {drawn}"));
    assert!(line.ends_with(" segundos") && line.contains('.'), "{line}");
}

#[test]
fn the_demo_panel_is_in_spanish() {
    let mut h = spanish_app();
    let menus = Registry::builtin().localized(Lang::Es).menus();
    let help = menus.last().expect("the help menu");
    alt_letter(&mut h, help.mnemonic);
    letter(&mut h, help.items[0].mnemonic);
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::Enter);
    assert_eq!(h.state().mode(), Mode::Demo);
    h.run_steps(3);
    let drawn = all_text(&h);
    for text in ["Paso 1 de ", "Siguiente", "Ejecutar todo", "Salir"] {
        assert!(drawn.contains(text), "{text}: {drawn}");
    }
}
