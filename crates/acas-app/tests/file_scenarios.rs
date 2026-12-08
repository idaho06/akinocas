//! Phase 8 scenarios (implementation-plan P8.6): whole flows through the app, with real files
//! in a temporary directory, a fake file chooser and a temporary config directory.

mod common;

use std::fs;
use std::path::Path;

use common::*;

use acas_app::app::AkinoApp;
use acas_app::config::{ConfigDir, PREFERENCES};
use acas_app::files::FakeChooser;
use acas_commands::Mode;
use acas_expr::parser::InputMode;
use acas_session::PanePlace;
use eframe::egui::{Key, Modifiers};

fn app_with(chooser: &FakeChooser, config: &Path) -> App {
    harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(config))
            .with_chooser(chooser.clone()),
    )
}

fn ctrl(h: &mut App, key: Key) {
    press_mods(h, key, Modifiers::CTRL);
    h.run_steps(3);
}

#[test]
fn save_new_and_open_recent_bring_the_session_and_plot_back() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, &config);
    author(&mut h, "x^2");
    author(&mut h, "x + 1");
    letter(&mut h, 'p');
    h.run_steps(3);
    press(&mut h, Key::Escape);
    let entries = h.state().session().entries().len();
    assert_eq!(h.state().session().curves().len(), 1);

    chooser.answer(Some(dir.path().join("work.acas")));
    ctrl(&mut h, Key::S);
    assert_eq!(h.state().title(), "AkinoCAS — work.acas");

    ctrl(&mut h, Key::N);
    assert!(h.state().session().entries().is_empty());
    assert_eq!(h.state().title(), "AkinoCAS");

    // File ▸ Open recent, Enter on the only file.
    alt_letter(&mut h, 'f');
    letter(&mut h, 'p');
    press(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().session().entries().len(), entries);
    assert_eq!(h.state().session().curves().len(), 1);
    assert_eq!(h.state().session().pane(), PanePlace::Beside);
    assert_eq!(h.state().title(), "AkinoCAS — work.acas");

    // A restart remembers the file.
    let h = app_with(&FakeChooser::new(), &config);
    assert_eq!(h.state().recent(), [dir.path().join("work.acas")]);
}

#[test]
fn quit_with_changes_then_save_writes_the_file_and_quits() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, &dir.path().join("config"));
    author(&mut h, "a + b");
    ctrl(&mut h, Key::Q);
    assert_eq!(h.state().mode(), Mode::Form);
    assert!(!h.state().quitting());
    chooser.answer(Some(dir.path().join("kept.acas")));
    press(&mut h, Key::Enter);
    h.run_steps(5);
    assert!(dir.path().join("kept.acas").exists());
    assert!(h.state().quitting());
}

#[test]
fn a_changed_preference_is_used_by_new_and_by_approximate() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let mut h = app_with(&FakeChooser::new(), &config);
    // File ▸ Preferences…: Input mode Word (w), then Digits 10.
    alt_letter(&mut h, 'f');
    letter(&mut h, 'r');
    letter(&mut h, 'w');
    // Past the session settings, Math font, Theme (P9.2a) and Simplify before plotting.
    for _ in 0..6 {
        press(&mut h, Key::Tab);
    }
    type_text(&mut h, "10");
    press(&mut h, Key::Enter);
    assert_eq!(h.state().status_text(), "Preferences saved");
    let text = fs::read_to_string(config.join(PREFERENCES)).unwrap();
    assert!(text.contains("input_mode = \"word\""), "{text}");
    assert!(text.contains("approximate_digits = 10"), "{text}");

    // The open session keeps its settings; New takes the preferred ones.
    assert_eq!(
        h.state().session().settings().input_mode,
        InputMode::Character
    );
    ctrl(&mut h, Key::N);
    assert_eq!(h.state().session().settings().input_mode, InputMode::Word);

    author(&mut h, "2^(1/2)");
    letter(&mut h, 'x');
    let form = h.state().form().expect("the Approximate form");
    let digits = form.fields.iter().find(|f| f.name == "digits").unwrap();
    assert_eq!(digits.text, "10");
}

#[test]
fn export_latex_and_svg_write_their_files() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, &dir.path().join("config"));
    author(&mut h, "x^2");
    letter(&mut h, 'p');
    h.run_steps(3);
    press(&mut h, Key::Escape);

    // File ▸ Export LaTeX… (e).
    chooser.answer(Some(dir.path().join("doc")));
    alt_letter(&mut h, 'f');
    letter(&mut h, 'e');
    h.run_steps(3);
    let tex = fs::read_to_string(dir.path().join("doc.tex")).expect("the .tex was written");
    assert!(tex.starts_with("\\documentclass{article}"), "{tex}");
    assert!(tex.contains("\\tag*{\\#1}"), "{tex}");
    assert_eq!(h.state().status_text(), "Exported doc.tex");

    // File ▸ Export plot as SVG/PNG… (x).
    chooser.answer(Some(dir.path().join("plot")));
    alt_letter(&mut h, 'f');
    letter(&mut h, 'x');
    h.run_steps(3);
    let svg = fs::read_to_string(dir.path().join("plot.svg")).expect("the .svg was written");
    assert!(svg.contains("class=\"curve\""));
    assert_eq!(h.state().status_text(), "Exported plot.svg");
    assert!(
        h.state().title().ends_with('*'),
        "exports do not save the session"
    );
}
