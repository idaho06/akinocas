//! The file runtime and dialog: the app shows the chooser for `ChooseFile`, writes and reads
//! files for `WriteFile`/`ReadFile`, keeps the title on the window, and routes the window's close
//! button through the unsaved form. Dialogs come from a [`FakeChooser`] and files live in a
//! temporary directory.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::*;

use acas_app::app::AkinoApp;
use acas_app::config::ConfigDir;
use acas_app::files::FakeChooser;
use acas_commands::{FilePurpose, FileRequest, Mode};
use acas_session::Session;
use eframe::egui::{self, Key, Modifiers, ViewportEvent, ViewportId};

/// The app with a fake chooser and its config in `config`.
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

/// Presses the window's close button.
fn close_button(h: &mut App) {
    h.input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    h.run_steps(3);
}

fn saved_file(dir: &Path, name: &str, texts: &[&str]) -> PathBuf {
    let mut s = Session::new();
    for text in texts {
        let expr = acas_expr::parser::parse(text, &s.parse_context()).expect("parses");
        s.append(expr, None, acas_session::Provenance::Authored);
    }
    let path = dir.join(name);
    s.save_to(&path).expect("saved");
    path
}

#[test]
fn ctrl_s_asks_for_a_file_and_writes_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    author(&mut h, "x + 1");
    chooser.answer(Some(dir.path().join("first")));
    ctrl(&mut h, Key::S);
    assert_eq!(
        chooser.requests(),
        [FileRequest {
            purpose: FilePurpose::Save,
            suggested: None
        }]
    );
    let path = dir.path().join("first.acas");
    let loaded = Session::load_from(&path).expect("the file was written");
    assert_eq!(&loaded, h.state().session());
    assert_eq!(h.state().file(), Some(path.as_path()));
    assert_eq!(h.state().title(), "AkinoCAS — first.acas");
    assert_eq!(h.state().status_text(), "Saved first.acas");
}

#[test]
fn the_recent_list_is_written_to_the_config_dir() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, &config);
    author(&mut h, "x");
    chooser.answer(Some(dir.path().join("s.acas")));
    ctrl(&mut h, Key::S);
    assert_eq!(h.state().recent(), [dir.path().join("s.acas")]);
    assert_eq!(
        ConfigDir::at(&config).load_recent(),
        [dir.path().join("s.acas")]
    );
}

#[test]
fn ctrl_o_reads_the_chosen_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = saved_file(dir.path(), "two.acas", &["a", "b + 1"]);
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    chooser.answer(Some(path.clone()));
    ctrl(&mut h, Key::O);
    assert_eq!(h.state().session().entries().len(), 2);
    assert_eq!(h.state().file(), Some(path.as_path()));
    assert_eq!(h.state().title(), "AkinoCAS — two.acas");
}

#[test]
fn opening_a_second_file_lays_out_its_entries_afresh() {
    // both files number their first entry 1: the formula drawn for it comes from the new file
    let dir = tempfile::tempdir().unwrap();
    let first = saved_file(dir.path(), "first.acas", &["a", "b + 1"]);
    let second = saved_file(dir.path(), "second.acas", &["c^2", "d"]);
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    chooser.answer(Some(first));
    ctrl(&mut h, Key::O);
    let before = h.state().layouts();
    chooser.answer(Some(second));
    ctrl(&mut h, Key::O);
    assert_eq!(h.state().layouts(), before + 2);
}

#[test]
fn a_cancelled_dialog_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    author(&mut h, "x");
    chooser.answer(None);
    ctrl(&mut h, Key::S);
    assert_eq!(h.state().file(), None);
    assert_eq!(h.state().title(), "AkinoCAS *");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn a_dialog_with_no_answer_yet_keeps_the_app_running() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    author(&mut h, "x");
    ctrl(&mut h, Key::S);
    h.run_steps(5);
    assert_eq!(h.state().file(), None);
    chooser.answer(Some(dir.path().join("late.acas")));
    h.run_steps(3);
    assert_eq!(
        h.state().file(),
        Some(dir.path().join("late.acas").as_path())
    );
}

#[test]
fn a_failed_write_shows_in_the_status_line() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    author(&mut h, "x");
    chooser.answer(Some(dir.path().join("missing").join("s.acas")));
    ctrl(&mut h, Key::S);
    assert!(
        h.state().status_text().starts_with("Save: "),
        "{}",
        h.state().status_text()
    );
    assert_eq!(h.state().file(), None);
}

#[test]
fn a_missing_recent_file_is_dropped_and_the_list_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let kept = saved_file(dir.path(), "kept.acas", &["a"]);
    let gone = dir.path().join("gone.acas");
    let config = ConfigDir::at(dir.path().join("config"));
    config.save_recent(&[gone.clone(), kept.clone()]).unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, config.dir().unwrap());
    assert_eq!(h.state().recent(), [gone.clone(), kept.clone()]);
    // File ▸ Open recent, then Enter on the first (missing) file.
    alt_letter(&mut h, 'f');
    letter(&mut h, 'p');
    press(&mut h, Key::Enter);
    h.run_steps(3);
    assert!(
        h.state().status_text().starts_with("Open: "),
        "{}",
        h.state().status_text()
    );
    assert_eq!(h.state().recent(), std::slice::from_ref(&kept));
    assert_eq!(config.load_recent(), [kept]);
}

#[test]
fn the_window_title_follows_the_state() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    h.run_steps(2);
    assert_eq!(h.state().title(), "AkinoCAS");
    author(&mut h, "x");
    assert_eq!(h.state().title(), "AkinoCAS *");
    let sent: Vec<String> = h
        .output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .map(|v| {
            v.commands
                .iter()
                .filter_map(|c| match c {
                    egui::ViewportCommand::Title(t) => Some(t.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    // The title is sent when it changes; the last frame may or may not carry it, so only check
    // that nothing stale was sent.
    assert!(sent.iter().all(|t| t == "AkinoCAS *"), "{sent:?}");
}

// ---------------------------------------------------------------- the close button

#[test]
fn closing_a_clean_session_quits() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_with(&FakeChooser::new(), dir.path());
    close_button(&mut h);
    assert!(h.state().quitting());
}

#[test]
fn closing_with_changes_asks_and_the_option_key_quits_at_once() {
    // The unsaved form has one choice field, so its option letter submits at once.
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_with(&FakeChooser::new(), dir.path());
    author(&mut h, "x");
    close_button(&mut h);
    assert!(!h.state().quitting());
    assert_eq!(h.state().mode(), Mode::Form);
    letter(&mut h, 'd');
    h.run_steps(3);
    assert!(h.state().quitting());
}

#[test]
fn closing_with_changes_and_the_cancel_key_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_with(&FakeChooser::new(), dir.path());
    author(&mut h, "x");
    close_button(&mut h);
    letter(&mut h, 'c');
    h.run_steps(3);
    assert!(!h.state().quitting());
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn closing_with_changes_and_save_writes_then_quits() {
    let dir = tempfile::tempdir().unwrap();
    let chooser = FakeChooser::new();
    let mut h = app_with(&chooser, dir.path());
    author(&mut h, "x");
    close_button(&mut h);
    chooser.answer(Some(dir.path().join("kept.acas")));
    press(&mut h, Key::Enter);
    h.run_steps(5);
    assert!(dir.path().join("kept.acas").exists());
    assert!(h.state().quitting());
}

#[test]
fn ctrl_q_with_a_clean_session_quits() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = app_with(&FakeChooser::new(), dir.path());
    ctrl(&mut h, Key::Q);
    assert!(h.state().quitting());
}

#[test]
fn an_app_with_no_chooser_treats_every_dialog_as_cancelled() {
    let mut h = harness(AkinoApp::new().expect("app"));
    author(&mut h, "x");
    ctrl(&mut h, Key::S);
    assert_eq!(h.state().file(), None);
    assert_eq!(h.state().mode(), Mode::Home);
}
