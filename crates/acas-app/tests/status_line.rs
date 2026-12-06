//! The status line in the window (implementation-plan P6.3; interaction.md §1; derive-reference
//! §1 and check 22): three parts — the mode and settings, the message or the origin, and the
//! time: `computing… 1.2 seconds` while a job runs, Derive's `Compute time: 0.1 seconds` after.

mod common;
use common::*;

use std::sync::atomic::Ordering;

use eframe::egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};

/// The text of the label that contains `part`, if there is one (egui gives a label's text as
/// its accessibility value).
fn label_with(h: &App<Gate>, part: &str) -> Option<String> {
    h.query_by_label_contains(part)
        .and_then(|node| node.accesskit_node().value())
}

#[test]
fn the_mode_and_the_settings_show() {
    let mut h = app();
    h.run();
    assert!(
        h.query_by_label("HOME · char · normal · real · rad")
            .is_some(),
        "the left part of the status line"
    );
    letter(&mut h, 'a');
    assert!(
        h.query_by_label("AUTHOR · char · normal · real · rad")
            .is_some()
    );
}

#[test]
fn a_running_job_shows_its_time() {
    let (mut h, _open) = slow_app();
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    let time = label_with(&h, "computing…").expect("the running time");
    assert!(
        time.starts_with("computing… ") && time.ends_with(" seconds"),
        "{time}"
    );
}

#[test]
fn a_finished_job_shows_its_compute_time() {
    let (mut h, open) = slow_app();
    open.store(true, Ordering::SeqCst);
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    frames_until_idle(&mut h);
    h.run_steps(2);
    assert!(label_with(&h, "computing…").is_none());
    let time = label_with(&h, "Compute time: ").expect("the compute time");
    assert!(time.ends_with(" seconds"), "{time}");
    assert!(
        h.query_by_label("Simplify(#1)").is_some(),
        "the origin still shows"
    );
}

#[test]
fn an_aborted_job_shows_no_compute_time() {
    // derive-reference check 24: Derive's message line says only `Aborted`.
    let (mut h, _open) = slow_app();
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    tap(&mut h, Key::Escape, None);
    frames_until_idle(&mut h);
    h.run_steps(2);
    assert!(label_with(&h, "Compute time").is_none());
    assert!(label_with(&h, "computing…").is_none());
}

#[test]
fn no_time_shows_before_any_job() {
    let (h, _open) = slow_app();
    assert!(label_with(&h, "Compute time").is_none());
    assert!(label_with(&h, "computing…").is_none());
}
