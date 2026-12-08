//! The theme (implementation-plan P9.2b; ADR 0031 §6): the app applies the theme preference to
//! egui at start-up and whenever it changes (View ▸ Theme, the preferences form), and the math
//! ink follows the theme's text colour.

mod common;
use common::*;

use std::fs;

use acas_app::app::AkinoApp;
use acas_app::config::{ConfigDir, PREFERENCES};
use eframe::egui::{self, Color32, Key, Modifiers};

fn app_in(dir: &std::path::Path) -> App {
    harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir)),
    )
}

fn theme_preference(h: &App) -> egui::ThemePreference {
    h.ctx.options(|o| o.theme_preference)
}

/// View ▸ Theme through the palette.
fn view_theme(h: &mut App) {
    press_mods(h, Key::P, Modifiers::CTRL);
    type_text(h, "theme");
    press(h, Key::Enter);
    h.run_steps(3);
}

/// The colours the glyph meshes of the last frame are painted with.
fn glyph_colours(h: &App) -> Vec<Color32> {
    let mut colours: Vec<Color32> = glyph_meshes(h)
        .iter()
        .flat_map(|m| m.vertices.iter().map(|v| v.color))
        .collect();
    colours.dedup();
    colours
}

#[test]
fn the_preferred_theme_applies_at_start_up() {
    let dir = tempfile::tempdir().unwrap();
    // The test harness starts egui dark, so a light preference shows that it was applied.
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\ntheme = \"light\"\n",
    )
    .unwrap();
    let mut h = app_in(dir.path());
    h.run_steps(2);
    assert_eq!(theme_preference(&h), egui::ThemePreference::Light);
    assert_eq!(h.ctx.theme(), egui::Theme::Light);
}

#[test]
fn view_theme_cycles_the_applied_theme_and_saves_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_in(dir.path());
    h.run_steps(2);
    assert_eq!(theme_preference(&h), egui::ThemePreference::System);
    for (preference, written) in [
        (egui::ThemePreference::Light, "theme = \"light\""),
        (egui::ThemePreference::Dark, "theme = \"dark\""),
        (egui::ThemePreference::System, "theme = \"system\""),
    ] {
        view_theme(&mut h);
        assert_eq!(theme_preference(&h), preference);
        let text = fs::read_to_string(dir.path().join(PREFERENCES)).unwrap();
        assert!(text.contains(written), "{text}");
    }
}

#[test]
fn the_math_ink_follows_the_theme() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_in(dir.path());
    // Two entries; the first is not highlighted, so it is inked in the plain text colour.
    author(&mut h, "x^2");
    author(&mut h, "y");
    view_theme(&mut h); // Light
    let light_text = egui::Visuals::light().text_color();
    assert!(
        glyph_colours(&h).contains(&light_text),
        "{:?}",
        glyph_colours(&h)
    );
    view_theme(&mut h); // Dark
    let dark_text = egui::Visuals::dark().text_color();
    let dark = glyph_colours(&h);
    assert!(dark.contains(&dark_text), "{dark:?}");
    assert!(!dark.contains(&light_text), "{dark:?}");
}
