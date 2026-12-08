//! A session file given on the command line (implementation-plan P9.3b; ADR 0031 §8;
//! research/spike-s9-package.md §5): `akinocas file.acas` opens the file on the first frame, as
//! File ▸ Open would, so the Windows installer's `.acas` association works.

mod common;
use common::*;

use std::fs;
use std::path::PathBuf;

use acas_app::app::AkinoApp;
use acas_app::args::file_argument;
use acas_app::config::ConfigDir;
use acas_expr::build::*;
use acas_session::{Provenance, Session};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_first_plain_argument_is_the_file() {
    assert_eq!(file_argument(args(&["akinocas"])), None);
    assert_eq!(
        file_argument(args(&["akinocas", "a.acas"])),
        Some(PathBuf::from("a.acas"))
    );
    assert_eq!(file_argument(args(&["akinocas", "--engine-worker"])), None);
    assert_eq!(
        file_argument(args(&[
            "akinocas",
            "--flag",
            "C:\\Users\\me\\b.acas",
            "c.acas"
        ])),
        Some(PathBuf::from("C:\\Users\\me\\b.acas"))
    );
}

#[test]
fn the_app_opens_the_file_on_its_first_frame() {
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
