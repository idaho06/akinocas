//! The engine on its own thread (implementation-plan P6.7b; ADR 0026 §3, ADR 0027 §2, §12;
//! derive-reference check 24): while a job runs the window keeps answering keys, a second
//! engine command is refused, `Esc` cancels the job (`aborted`, nothing appended), and an
//! answer arrives without any key being pressed.

mod common;
use common::*;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use acas_app::app::AkinoApp;
use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOutput, EngineRequest, EngineResponse,
};
use acas_expr::build::*;
use eframe::egui::Key;

/// An engine that answers `2*x` only once its gate is opened, and `Cancelled` when its cancel
/// token is set first: a stand-in for a long computation.
struct Gate {
    open: Arc<AtomicBool>,
}

impl Engine for Gate {
    fn capabilities(&self) -> Capabilities {
        Capabilities::all()
    }

    fn run(&mut self, _req: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        let start = Instant::now();
        loop {
            if cancel.is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            if self.open.load(Ordering::SeqCst) {
                return Ok(EngineOutput {
                    results: vec![mul(vec![int(2), sym("x")])],
                    note: None,
                });
            }
            if start.elapsed() > Duration::from_secs(10) {
                return Err(EngineError::Timeout);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// An app over a closed [`Gate`] with `x+x` authored, and the gate's handle.
fn slow_app() -> (App<Gate>, Arc<AtomicBool>) {
    let open = Arc::new(AtomicBool::new(false));
    let gate = Gate { open: open.clone() };
    let mut h = harness(AkinoApp::with_engine(gate).expect("app"));
    author(&mut h, "x+x");
    (h, open)
}

/// Runs frames, without any input, until no job is running (at most five seconds).
fn frames_until_idle(h: &mut App<Gate>) {
    let start = Instant::now();
    while h.state().busy() {
        assert!(start.elapsed() < Duration::from_secs(5), "still busy");
        std::thread::sleep(Duration::from_millis(2));
        h.step();
    }
}

#[test]
fn s_returns_at_once_and_the_app_is_busy() {
    let (mut h, _open) = slow_app();
    let start = Instant::now();
    tap(&mut h, Key::S, Some("s"));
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
    tap(&mut h, Key::S, Some("s"));
    assert_eq!(h.state().status_text(), "computing… (Esc cancels)");
}

#[test]
fn the_answer_arrives_without_a_key() {
    let (mut h, open) = slow_app();
    tap(&mut h, Key::S, Some("s"));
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
    frames_until_idle(&mut h);
    let requests = h.state().requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].op.expr(), &add(vec![sym("x"), sym("x")]));
}
