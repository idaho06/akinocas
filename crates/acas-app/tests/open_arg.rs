//! A session file given on the command line: `akinocas file.acas` opens the file on the first
//! frame, as File ▸ Open would, so the Windows installer's `.acas` association works. A file
//! with an unreadable entry asks what to do, except in the windowed MCP mode, which refuses it.

mod common;
use common::*;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use acas_app::app::AkinoApp;
use acas_app::args::Cli;
use acas_app::config::ConfigDir;
use acas_commands::{McpRequest, Mode};
use acas_expr::build::*;
use acas_session::{Provenance, Session};
use clap::error::ErrorKind;

fn parse(list: &[&str]) -> Result<Cli, clap::Error> {
    Cli::from_args(list.iter().copied())
}

#[test]
fn no_argument_opens_nothing() {
    assert_eq!(
        parse(&["akinocas"]).expect("parses"),
        Cli {
            file: None,
            engine_worker: false,
            eval: None,
            mcp: false,
            headless: false
        }
    );
}

#[test]
fn one_argument_is_the_file() {
    let cli = parse(&["akinocas", "a.acas"]).expect("parses");
    assert_eq!(cli.file, Some(PathBuf::from("a.acas")));
    let cli = parse(&["akinocas", "C:\\My Files\\b.acas"]).expect("parses");
    assert_eq!(cli.file, Some(PathBuf::from("C:\\My Files\\b.acas")));
}

#[test]
fn the_worker_flag_is_accepted_and_hidden() {
    let cli = parse(&["akinocas", "--engine-worker"]).expect("parses");
    assert!(cli.engine_worker);
    assert_eq!(cli.file, None);
    let help = parse(&["akinocas", "--help"]).unwrap_err();
    assert_eq!(help.kind(), ErrorKind::DisplayHelp);
    assert!(!help.to_string().contains("engine-worker"), "{help}");
}

#[test]
fn the_eval_flag_takes_the_expression() {
    let cli = parse(&["akinocas", "--eval", "2x+3x"]).expect("parses");
    assert_eq!(cli.eval, Some("2x+3x".to_owned()));
    assert_eq!(cli.file, None);
    assert!(!cli.engine_worker);
}

#[test]
fn eval_conflicts_with_a_file_argument() {
    assert_eq!(
        parse(&["akinocas", "--eval", "x", "session.acas"])
            .unwrap_err()
            .kind(),
        ErrorKind::ArgumentConflict
    );
}

#[test]
fn the_mcp_flag_serves_instead_of_opening_a_window() {
    let cli = parse(&["akinocas", "--mcp"]).expect("parses");
    assert!(cli.mcp);
    assert!(!cli.headless);
    assert_eq!(cli.file, None);
    // A session file may come along.
    let cli = parse(&["akinocas", "--mcp", "s.acas"]).expect("parses");
    assert!(cli.mcp);
    assert_eq!(cli.file, Some(PathBuf::from("s.acas")));
}

#[test]
fn headless_requires_mcp() {
    assert_eq!(
        parse(&["akinocas", "--headless"]).unwrap_err().kind(),
        ErrorKind::MissingRequiredArgument
    );
    assert!(parse(&["akinocas", "--mcp", "--headless"]).is_ok());
}

#[test]
fn mcp_conflicts_with_eval() {
    assert_eq!(
        parse(&["akinocas", "--mcp", "--eval", "x"])
            .unwrap_err()
            .kind(),
        ErrorKind::ArgumentConflict
    );
}

#[test]
fn version_and_bad_arguments_are_clap_errors() {
    assert_eq!(
        parse(&["akinocas", "--version"]).unwrap_err().kind(),
        ErrorKind::DisplayVersion
    );
    assert_eq!(
        parse(&["akinocas", "--bogus"]).unwrap_err().kind(),
        ErrorKind::UnknownArgument
    );
    assert!(parse(&["akinocas", "a.acas", "b.acas"]).is_err());
}

#[test]
fn the_app_opens_the_file_on_its_first_frame() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    let mut session = Session::new();
    session.append(sym("x"), None, Provenance::Authored);
    session.append(int(2), None, Provenance::Authored);
    fs::write(&path, session.to_json().expect("serializes")).unwrap();
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path().join("config")))
            .with_open(path.clone()),
    );
    h.run_steps(3);
    assert_eq!(h.state().session().entries().len(), 2);
    assert_eq!(h.state().status_text(), "Opened s.acas");
}

#[test]
fn a_missing_file_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path().join("config")))
            .with_open(dir.path().join("missing.acas")),
    );
    h.run_steps(3);
    assert!(h.state().session().entries().is_empty());
    assert!(
        h.state().status_text().starts_with("Open: "),
        "{}",
        h.state().status_text()
    );
}

/// Writes a session file of two entries, the second unreadable, to `dir/s.acas`.
fn write_unreadable(dir: &Path) -> PathBuf {
    let mut session = Session::new();
    session.append(sym("x"), None, Provenance::Authored);
    session.append(sym("placeholder"), None, Provenance::Authored);
    let text = session
        .to_json()
        .expect("serializes")
        .replace("\"placeholder\"", "\"trace(v) := v^2\"");
    let path = dir.join("s.acas");
    fs::write(&path, text).expect("writes");
    path
}

#[test]
fn an_unreadable_entry_is_asked_about_on_the_first_frame() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_unreadable(dir.path());
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path().join("config")))
            .with_open(path),
    );
    h.run_steps(3);
    assert_eq!(h.state().mode(), Mode::Form);
    assert!(h.state().session().entries().is_empty());
    letter(&mut h, 'k');
    assert_eq!(h.state().session().entries().len(), 2);
    assert_eq!(
        h.state().status_text(),
        "Opened s.acas (1 entry kept as comments)"
    );
}

#[test]
fn the_windowed_mcp_mode_refuses_an_unreadable_start_up_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_unreadable(dir.path());
    let (_requests, receiver) = mpsc::channel::<McpRequest>();
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path().join("config")))
            .with_mcp_requests(receiver)
            .with_open(path),
    );
    h.run_steps(3);
    assert!(h.state().form().is_none());
    assert!(h.state().session().entries().is_empty());
    assert_eq!(
        h.state().status_text(),
        "Open: entry #2: the entry text \"trace(v) := v^2\" does not parse as a canonical \
         expression: this name is reserved at bytes 0..5"
    );
}

#[test]
fn the_windowed_mcp_mode_opens_a_readable_start_up_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    let mut session = Session::new();
    session.append(sym("x"), None, Provenance::Authored);
    fs::write(&path, session.to_json().expect("serializes")).unwrap();
    let (_requests, receiver) = mpsc::channel::<McpRequest>();
    let mut h = harness(
        AkinoApp::new()
            .expect("app")
            .with_config(ConfigDir::at(dir.path().join("config")))
            .with_mcp_requests(receiver)
            .with_open(path),
    );
    h.run_steps(3);
    assert_eq!(h.state().session().entries().len(), 1);
    assert_eq!(h.state().status_text(), "Opened s.acas");
}
