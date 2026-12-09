//! The welcome screen (ADR 0036): starting the app without a session file shows a Derive-style
//! welcome text in the entry list's space — app name and version big and centered, copyright,
//! license, the main libraries with their licenses (symplex first) and a dedication — in the
//! configured math font. Any first user action (a key, a click, a wheel step) dismisses it and
//! still runs; opening a file on the command line shows no welcome at all.

mod common;
use common::*;

use std::fs;

use acas_app::app::AkinoApp;
use acas_app::config::{ConfigDir, PREFERENCES};
use acas_app::welcome;
use acas_commands::Mode;
use acas_expr::build::*;
use acas_session::{Provenance, Session};
use eframe::egui::{
    Event, FontFamily, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2,
    Shape, TouchPhase, Vec2,
};
use egui_kittest::kittest::Queryable;

/// The app as the executable starts it without a session file: with the welcome screen.
fn welcome_app() -> App {
    harness(AkinoApp::new().expect("app").with_welcome())
}

/// The galley of the text shape drawn with `text`, if any.
fn galley_of(h: &App, text: &str) -> Option<std::sync::Arc<eframe::egui::text::Galley>> {
    shapes(h).into_iter().find_map(|s| match s {
        Shape::Text(t) if t.galley.text() == text => Some(t.galley),
        _ => None,
    })
}

// ---------------------------------------------------------------- the content

#[test]
fn the_content_names_the_app_its_version_copyright_license_and_dedication() {
    let lines = welcome::lines();
    let has = |text: &str| lines.iter().any(|l| l.text == text);
    assert!(has("AkinoCAS"), "the app name");
    assert!(
        has(&format!("Version {}", env!("CARGO_PKG_VERSION"))),
        "the version"
    );
    assert!(
        has("Copyright (C) 2026 César (Idaho06) Rodríguez Moreno"),
        "the copyright line"
    );
    assert!(
        lines.iter().any(|l| l.text.contains("GPL-3.0-or-later")),
        "the license"
    );
    assert!(
        has("To my lovely daughters, Raquel and Ester"),
        "the dedication"
    );
}

#[test]
fn symplex_is_the_first_library_and_every_library_names_its_license() {
    let libraries = welcome::libraries();
    assert!(
        libraries.first().is_some_and(|(name, _)| name.starts_with("symplex")),
        "symplex first: {libraries:?}"
    );
    for (name, license) in libraries {
        assert!(!license.is_empty(), "{name} has no license");
    }
    // The owner's list: no rfd, clap, winit, toml or directories.
    for (name, _) in libraries {
        for excluded in ["rfd", "clap", "winit", "toml", "directories"] {
            assert!(!name.contains(excluded), "{name} mentions {excluded}");
        }
    }
    // The welcome lists every library it names.
    let lines = welcome::lines();
    for (name, license) in libraries {
        assert!(
            lines
                .iter()
                .any(|l| l.text.contains(name) && l.text.contains(license)),
            "no welcome line for {name} ({license})"
        );
    }
}

#[test]
fn the_name_is_the_biggest_line_and_the_version_comes_second() {
    let lines = welcome::lines();
    let name = lines.iter().find(|l| l.text == "AkinoCAS").expect("the name");
    let version = lines
        .iter()
        .find(|l| l.text.starts_with("Version "))
        .expect("the version");
    assert!(name.scale > version.scale, "{name:?} vs {version:?}");
    assert!(
        lines
            .iter()
            .skip(1)
            .all(|l| l.scale <= version.scale || l.text.is_empty()),
        "nothing bigger than the version after it: {lines:?}"
    );
    assert_eq!(lines.first().map(|l| l.text.as_str()), Some("AkinoCAS"));
}

// ---------------------------------------------------------------- showing and dismissing

#[test]
fn shown_on_start_in_the_entry_area() {
    let mut h = welcome_app();
    h.run_steps(2);
    assert!(h.state().welcome());
    assert!(h.query_by_label("AkinoCAS").is_some());
    assert!(
        h.query_by_label_contains("To my lovely daughters, Raquel and Ester")
            .is_some()
    );
    assert!(h.query_by_label_contains("symplex").is_some());
    assert!(
        h.query_by_label_contains(&format!("Version {}", env!("CARGO_PKG_VERSION")))
            .is_some()
    );
}

#[test]
fn not_shown_by_default() {
    let mut h = app();
    h.run_steps(2);
    assert!(!h.state().welcome());
    assert!(h.query_by_label("AkinoCAS").is_none());
}

#[test]
fn a_key_dismisses_it_and_still_runs_its_command() {
    let mut h = welcome_app();
    h.run_steps(2);
    letter(&mut h, 'a');
    assert!(!h.state().welcome(), "the first key dismissed it");
    assert_eq!(h.state().mode(), Mode::Author, "and still ran author.start");
    assert!(h.query_by_label("AkinoCAS").is_none());
}

#[test]
fn escape_dismisses_it_without_a_command() {
    let mut h = welcome_app();
    h.run_steps(2);
    press(&mut h, Key::Escape);
    assert!(!h.state().welcome());
    assert_eq!(h.state().mode(), Mode::Home);
}

#[test]
fn a_click_dismisses_it() {
    let mut h = welcome_app();
    h.run_steps(2);
    let pos = Pos2::new(450.0, 300.0);
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
    assert!(!h.state().welcome());
    assert!(h.query_by_label("AkinoCAS").is_none());
}

#[test]
fn a_wheel_step_dismisses_it() {
    let mut h = welcome_app();
    h.run_steps(2);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(0.0, -1.0),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
    assert!(!h.state().welcome());
}

#[test]
fn moving_the_pointer_does_not_dismiss_it() {
    let mut h = welcome_app();
    h.run_steps(2);
    h.event(Event::PointerMoved(Pos2::new(10.0, 10.0)));
    h.run_steps(2);
    assert!(h.state().welcome(), "a hover is no action");
    assert!(h.query_by_label("AkinoCAS").is_some());
}

#[test]
fn a_session_file_on_the_command_line_shows_no_welcome() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    let mut session = Session::new();
    session.append(sym("x"), None, Provenance::Authored);
    session.append(int(2), None, Provenance::Authored);
    fs::write(&path, session.to_json()).unwrap();
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path().join("config")))
            .with_welcome()
            .with_open(path),
    );
    h.run_steps(3);
    assert!(!h.state().welcome(), "the file opened instead");
    assert_eq!(h.state().session().entries().len(), 2);
    assert_eq!(h.state().status_text(), "Opened s.acas");
    assert!(h.query_by_label("AkinoCAS").is_none());
}

// ---------------------------------------------------------------- the font

#[test]
fn the_text_is_in_the_configured_math_font_at_math_size_scales() {
    let mut h = welcome_app();
    h.run_steps(2);
    let title = galley_of(&h, "AkinoCAS").expect("the title is drawn");
    let format = &title.job.sections[0].format;
    assert_eq!(
        format.font_id.family,
        FontFamily::Name("STIX Two Math".into()),
        "the default math font"
    );
    // The default math size is 22 points and the name's scale is 2.5.
    assert!(
        (format.font_id.size - 22.0 * 2.5).abs() < 0.01,
        "size {}",
        format.font_id.size
    );
    let body = galley_of(&h, "To my lovely daughters, Raquel and Ester").expect("the dedication");
    assert!(
        (body.job.sections[0].format.font_id.size - 22.0).abs() < 0.01,
        "the body is one math size"
    );
}

#[test]
fn the_font_follows_the_math_font_preference() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(PREFERENCES),
        "[appearance]\nmath_font = \"Latin Modern Math\"\n",
    )
    .unwrap();
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path()))
            .with_welcome(),
    );
    h.run_steps(2);
    assert!(h.state().welcome());
    let title = galley_of(&h, "AkinoCAS").expect("the title is drawn");
    assert_eq!(
        title.job.sections[0].format.font_id.family,
        FontFamily::Name("Latin Modern Math".into())
    );
}
