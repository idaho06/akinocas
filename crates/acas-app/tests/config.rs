//! The config directory: preferences, key map
//! and recent files read at start-up and written back, always in a temporary directory.

mod common;

use std::fs;
use std::path::PathBuf;

use common::*;

use acas_app::app::AkinoApp;
use acas_app::config::{ConfigDir, KEYMAP, PREFERENCES, RECENT};
use acas_commands::{Lang, Mode, Preferences, Registry};
use acas_expr::parser::InputMode;
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;

fn app_in(dir: &std::path::Path) -> App {
    harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir)),
    )
}

// ---------------------------------------------------------------- ConfigDir

#[test]
fn an_empty_or_missing_dir_gives_the_defaults_with_no_issue() {
    let dir = tempfile::tempdir().unwrap();
    for config in [
        ConfigDir::at(dir.path()),
        ConfigDir::at(dir.path().join("missing")),
        ConfigDir::none(),
    ] {
        assert_eq!(config.load_preferences(), (Preferences::default(), vec![]));
        assert!(config.load_recent().is_empty());
        let (_, issues) = config.load_keymap(&Registry::builtin());
        assert!(issues.is_empty(), "{issues:?}");
    }
}

#[test]
fn the_platform_dir_ends_in_akinocas() {
    let config = ConfigDir::platform();
    let dir = config.dir().expect("a config dir on Linux and Windows");
    assert!(
        dir.to_string_lossy().to_lowercase().contains("akinocas"),
        "{dir:?}"
    );
}

#[test]
fn preferences_are_written_into_a_new_dir_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let config = ConfigDir::at(dir.path().join("new").join("config"));
    let prefs = Preferences {
        approximate_digits: 12,
        math_size: 30,
        ..Preferences::default()
    };
    config.save_preferences(&prefs).unwrap();
    assert!(config.dir().unwrap().join(PREFERENCES).exists());
    assert_eq!(config.load_preferences(), (prefs, vec![]));
}

#[test]
fn the_recent_list_is_written_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let config = ConfigDir::at(dir.path());
    let files = vec![PathBuf::from("/w/b.acas"), PathBuf::from("/w/a b.acas")];
    config.save_recent(&files).unwrap();
    let text = fs::read_to_string(dir.path().join(RECENT)).unwrap();
    assert!(text.contains("files = "), "{text}");
    assert_eq!(config.load_recent(), files);
}

#[test]
fn an_unreadable_recent_list_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(RECENT), "files = 3").unwrap();
    assert!(ConfigDir::at(dir.path()).load_recent().is_empty());
}

#[test]
fn an_unknown_font_keeps_the_default_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nmath_font = \"Comic Math\"\n",
    )
    .unwrap();
    let (prefs, issues) = ConfigDir::at(dir.path()).load_preferences();
    assert_eq!(prefs.math_font, "STIX Two Math");
    assert_eq!(
        issues,
        ["preferences: math_font: unknown font \"Comic Math\""]
    );
}

#[test]
fn keymap_issues_are_named() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(KEYMAP), "\"no.such\" = \"Q\"\n").unwrap();
    let (_, issues) = ConfigDir::at(dir.path()).load_keymap(&Registry::builtin());
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].starts_with("keymap: "), "{issues:?}");
}

// ---------------------------------------------------------------- the app at start-up

#[test]
fn the_app_uses_the_preferred_font_and_size() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nmath_font = \"Latin Modern Math\"\nmath_size = 30\n",
    )
    .unwrap();
    let h = app_in(dir.path());
    assert_eq!(h.state().math_font(), "Latin Modern Math");
    assert_eq!(h.state().math_size(), 30.0);
    assert_eq!(h.state().status_text(), "");
}

#[test]
fn the_default_font_and_size_without_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let h = app_in(dir.path());
    assert_eq!(h.state().math_font(), "STIX Two Math");
    assert_eq!(h.state().math_size(), 22.0);
    let h = harness(AkinoApp::new().expect("app"));
    assert_eq!(h.state().math_size(), 22.0);
}

#[test]
fn the_first_session_takes_the_preferred_settings_and_is_clean() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[session_defaults]\ninput_mode = \"word\"\n[command_defaults]\napproximate_digits = 9\n",
    )
    .unwrap();
    let h = app_in(dir.path());
    assert_eq!(h.state().session().settings().input_mode, InputMode::Word);
    assert_eq!(h.state().prefs().approximate_digits, 9);
    assert_eq!(h.state().title(), "AkinoCAS");
}

#[test]
fn issues_show_in_the_status_line() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nmath_size = 1000\n[engine]\ntime_limit_seconds = 0\n",
    )
    .unwrap();
    fs::write(dir.path().join(KEYMAP), "\"no.such\" = \"Q\"\n").unwrap();
    let h = app_in(dir.path());
    let status = h.state().status_text();
    assert!(status.contains("preferences: math_size: "), "{status}");
    assert!(
        status.contains("; preferences: time_limit_seconds: "),
        "{status}"
    );
    assert!(status.contains("; keymap: "), "{status}");
}

#[test]
fn the_key_map_file_rebinds_a_command() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(KEYMAP), "\"algebra.simplify\" = \"Q\"\n").unwrap();
    let mut h = app_in(dir.path());
    author(&mut h, "x + x");
    letter(&mut h, 'q');
    assert_eq!(h.state().mode(), Mode::Form);
    press(&mut h, Key::Escape);
    letter(&mut h, 's');
    assert_eq!(h.state().mode(), Mode::Home, "S no longer simplifies");
}

#[test]
fn the_recent_files_are_loaded_at_start_up() {
    let dir = tempfile::tempdir().unwrap();
    let files = vec![PathBuf::from("/w/b.acas")];
    ConfigDir::at(dir.path()).save_recent(&files).unwrap();
    let h = app_in(dir.path());
    assert_eq!(h.state().recent(), files);
}

// ---------------------------------------------------------------- the preferences form

#[test]
fn the_forms_fonts_are_the_bundled_fonts() {
    let bundled: Vec<&str> = acas_render::MathFont::bundled()
        .iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(acas_commands::prefs::MATH_FONTS.to_vec(), bundled);
}

/// File ▸ Preferences…, the math font's second option and a math size of 30, then `Enter`.
fn change_font_and_size(h: &mut App) {
    alt_letter(h, 'f');
    letter(h, 'f');
    assert_eq!(h.state().mode(), Mode::Form);
    for _ in 0..4 {
        press(h, Key::Tab);
    }
    letter(h, '2');
    // Past Theme, Language, Simplify before plotting, Evaluation order, the copy format and
    // Digits.
    for _ in 0..6 {
        press(h, Key::Tab);
    }
    type_text(h, "30");
    press(h, Key::Enter);
}

#[test]
fn the_preferences_form_saves_the_file_and_applies_the_font_and_size() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_in(dir.path());
    change_font_and_size(&mut h);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().status_text(), "Preferences saved");
    assert_eq!(h.state().math_font(), "Latin Modern Math");
    assert_eq!(h.state().math_size(), 30.0);
    let (prefs, issues) = ConfigDir::at(dir.path()).load_preferences();
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(prefs.math_font, "Latin Modern Math");
    assert_eq!(prefs.math_size, 30);
    // A restart reads them back.
    let h = app_in(dir.path());
    assert_eq!(h.state().math_font(), "Latin Modern Math");
    assert_eq!(h.state().math_size(), 30.0);
}

#[test]
fn a_preferences_write_error_shows_in_the_status_line() {
    let dir = tempfile::tempdir().unwrap();
    // The config "directory" is a file, so it cannot be created.
    let blocker = dir.path().join("config");
    fs::write(&blocker, "").unwrap();
    let mut h = app_in(&blocker);
    change_font_and_size(&mut h);
    assert!(
        h.state().status_text().starts_with("preferences: "),
        "{}",
        h.state().status_text()
    );
    assert_eq!(h.state().math_size(), 30.0, "applied even when not saved");
}

// ---------------------------------------------------------------- the language

#[test]
fn auto_follows_the_system_locale() {
    let app = || AkinoApp::new().expect("app");
    assert_eq!(app().lang(), Lang::En);
    assert_eq!(
        app().with_system_locale(Some("es_ES.UTF-8")).lang(),
        Lang::Es
    );
    assert_eq!(app().with_system_locale(Some("en-US")).lang(), Lang::En);
    assert_eq!(app().with_system_locale(None).lang(), Lang::En);
}

#[test]
fn a_preferred_language_wins_over_the_system_locale() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nlanguage = \"en-US\"\n",
    )
    .unwrap();
    let app = AkinoApp::new()
        .expect("app")
        .with_config(ConfigDir::at(dir.path()))
        .with_system_locale(Some("es-ES"));
    assert_eq!(app.lang(), Lang::En);
}

#[test]
fn the_preferences_form_changes_the_language_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_in(dir.path());
    alt_letter(&mut h, 'f');
    letter(&mut h, 'f');
    for _ in 0..6 {
        press(&mut h, Key::Tab);
    }
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    assert_eq!(h.state().lang(), Lang::Es);
    let (prefs, issues) = ConfigDir::at(dir.path()).load_preferences();
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(prefs.language, acas_commands::prefs::LanguagePref::EsEs);
}

#[test]
fn a_spanish_preference_shows_the_window_in_spanish() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nlanguage = \"es-ES\"\n",
    )
    .unwrap();
    let h = app_in(dir.path());
    assert!(h.query_by_label("Archivo").is_some());
    assert!(h.query_by_label("File").is_none());
}

#[test]
fn an_unknown_font_is_reported_in_the_language_the_file_asks_for() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nlanguage = \"es-ES\"\nmath_font = \"Comic Math\"\n",
    )
    .unwrap();
    let h = app_in(dir.path());
    assert_eq!(
        h.state().status_text(),
        "preferencias: math_font: fuente desconocida \"Comic Math\""
    );
}

#[test]
fn a_language_change_redraws_the_menus_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_in(dir.path());
    assert!(h.query_by_label("File").is_some());
    alt_letter(&mut h, 'f');
    letter(&mut h, 'f');
    for _ in 0..6 {
        press(&mut h, Key::Tab);
    }
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    h.run_steps(3);
    assert!(h.query_by_label("Archivo").is_some());
    // The Spanish menu letter opens the menu.
    alt_letter(&mut h, 'a');
    assert_eq!(h.state().mode(), Mode::Menu);
}

#[test]
fn a_spanish_form_shows_spanish_labels_and_choices() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nlanguage = \"es-ES\"\n",
    )
    .unwrap();
    let mut h = app_in(dir.path());
    let menus = Registry::builtin().localized(Lang::Es).menus();
    let file = &menus[0];
    let preferences = file
        .items
        .iter()
        .find(|item| item.command.as_str() == "app.preferences")
        .expect("the preferences item");
    alt_letter(&mut h, file.mnemonic);
    letter(&mut h, preferences.mnemonic);
    assert_eq!(h.state().mode(), Mode::Form);
    h.run_steps(3);
    for text in ["Idioma", "Sí", "Oscuro", "Spanish ES"] {
        assert!(h.query_by_label(text).is_some(), "{text}");
    }
}

// ---------------------------------------------------------------- font switch

/// File ▸ Preferences…, the math font's second option, then `Enter` (the size is kept).
fn change_font(h: &mut App) {
    alt_letter(h, 'f');
    letter(h, 'f');
    assert_eq!(h.state().mode(), Mode::Form);
    for _ in 0..4 {
        press(h, Key::Tab);
    }
    letter(h, '2');
    press(h, Key::Enter);
}

/// The bounding box of every glyph mesh, as `[min x, min y, max x, max y]`.
fn glyph_bounds(h: &App) -> Vec<[f32; 4]> {
    glyph_meshes(h)
        .iter()
        .map(|m| {
            let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for v in &m.vertices {
                b[0] = b[0].min(v.pos.x);
                b[1] = b[1].min(v.pos.y);
                b[2] = b[2].max(v.pos.x);
                b[3] = b[3].max(v.pos.y);
            }
            b
        })
        .collect()
}

#[test]
fn a_font_switch_measures_the_entry_rows_again() {
    // After a font switch the rows are measured again with the new font: the list must look as
    // if the app had started with the new font.
    let switched_dir = tempfile::tempdir().unwrap();
    let mut switched = app_in(switched_dir.path());
    author(&mut switched, "x^2/3 + sqrt(y)");
    author(&mut switched, "a + b");
    change_font(&mut switched);
    assert_eq!(switched.state().math_font(), "Latin Modern Math");
    switched.run_steps(3);

    let fresh_dir = tempfile::tempdir().unwrap();
    fs::write(
        fresh_dir.path().join(PREFERENCES),
        "[appearance]\nmath_font = \"Latin Modern Math\"\n",
    )
    .unwrap();
    let mut fresh = app_in(fresh_dir.path());
    author(&mut fresh, "x^2/3 + sqrt(y)");
    author(&mut fresh, "a + b");
    fresh.run_steps(3);

    assert_eq!(glyph_bounds(&switched), glyph_bounds(&fresh));
}

// ---------------------------------------------------------------- Through the key map

#[test]
fn moving_menu_open_in_the_key_map_frees_f10() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(KEYMAP), "\"menu.open\" = \"F12\"\n").unwrap();
    let mut h = app_in(dir.path());
    author(&mut h, "x");
    press(&mut h, Key::F10);
    assert_eq!(
        h.state().mode(),
        Mode::Home,
        "F10 no longer opens the menu bar"
    );
    press(&mut h, Key::F12);
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Menu, "F12 opens it");
    press(&mut h, Key::Escape);
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn f10_can_be_bound_to_another_command() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(KEYMAP),
        "\"menu.open\" = \"F12\"\n\"algebra.simplify\" = \"F10\"\n",
    )
    .unwrap();
    let mut h = app_in(dir.path());
    author(&mut h, "x + x");
    press(&mut h, Key::F10);
    assert_eq!(
        h.state().form().map(|f| f.command.as_str().to_string()),
        Some("algebra.simplify".to_string())
    );
}

#[test]
fn a_language_change_rebuilds_the_help_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_in(dir.path());
    let drawn = |h: &App, text: &str| {
        shapes(h).into_iter().any(|s| match s {
            eframe::egui::Shape::Text(t) => t.galley.text() == text,
            _ => false,
        })
    };
    press(&mut h, Key::F1);
    h.run_steps(3);
    assert!(drawn(&h, "Keys in HOME mode"));
    press(&mut h, Key::Escape);
    alt_letter(&mut h, 'f');
    letter(&mut h, 'f');
    for _ in 0..6 {
        press(&mut h, Key::Tab);
    }
    letter(&mut h, 's');
    press(&mut h, Key::Enter);
    press(&mut h, Key::F1);
    h.run_steps(3);
    assert!(drawn(&h, "Teclas del modo INICIO"));
}
