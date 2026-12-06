//! The engine on its own thread (implementation-plan P6.7b; ADR 0026 §3, ADR 0027 §2, §12;
//! derive-reference check 24): while a job runs the window keeps answering keys, a second
//! engine command is refused, `Esc` cancels the job (`aborted`, nothing appended), and an
//! answer arrives without any key being pressed.

mod common;
use common::*;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use acas_expr::build::*;
use eframe::egui::Key;

#[test]
fn s_returns_at_once_and_the_app_is_busy() {
    let (mut h, _open) = slow_app();
    let start = Instant::now();
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "the key did not block"
    );
    assert!(h.state().busy());
    assert_eq!(h.state().session().entries().len(), 1);
}

#[test]
fn the_window_answers_keys_while_a_job_runs() {
    let (mut h, _open) = slow_app();
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    tap(&mut h, Key::A, Some("a"));
    for c in "y".chars() {
        h.event(eframe::egui::Event::Text(c.to_string()));
    }
    h.run_steps(3);
    tap(&mut h, Key::Enter, None);
    assert_eq!(h.state().session().entries().len(), 2, "y was typed in");
    assert!(h.state().busy(), "the job still runs");
}

#[test]
fn a_second_s_is_refused_while_computing() {
    let (mut h, _open) = slow_app();
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    assert_eq!(h.state().status_text(), "computing… (Esc cancels)");
}

#[test]
fn the_answer_arrives_without_a_key() {
    let (mut h, open) = slow_app();
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    open.store(true, Ordering::SeqCst);
    frames_until_idle(&mut h);
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].expr(), Some(&mul(vec![int(2), sym("x")])));
    assert_eq!(h.state().status_text(), "Simplify(#1)");
}

#[test]
fn esc_cancels_the_job() {
    // derive-reference check 24: `Aborted`, nothing appended, the source still highlighted.
    let (mut h, _open) = slow_app();
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    tap(&mut h, Key::Escape, None);
    frames_until_idle(&mut h);
    assert_eq!(h.state().session().entries().len(), 1);
    assert_eq!(h.state().highlighted(), Some(1));
    assert_eq!(h.state().status_text(), "Simplify(#1): aborted");
}

#[test]
fn the_app_records_the_requests_it_sent() {
    let (mut h, open) = slow_app();
    open.store(true, Ordering::SeqCst);
    tap(&mut h, Key::S, Some("s"));
    tap(&mut h, Key::Enter, None); // the form's defaults (ADR 0027 §5)
    frames_until_idle(&mut h);
    let requests = h.state().requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].op.expr(), &add(vec![sym("x"), sym("x")]));
}
