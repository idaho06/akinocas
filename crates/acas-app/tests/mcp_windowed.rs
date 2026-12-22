//! The windowed MCP bridge: with `--mcp` and a display, the app serves the MCP server on a
//! thread and drains its request channel, whether or not the window is shown, dispatching
//! every request as `Action::Mcp` — so engine jobs run on the app's own engine host and the
//! reply reaches the request's channel when the job answers. Driven here with `egui_kittest`,
//! or with `eframe::App::logic` alone for a window that is not shown, and a scripted
//! `FakeEngine`.

mod common;
use common::*;

use std::ffi::OsStr;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use acas_app::app::AkinoApp;
use acas_commands::{McpOp, McpReply, McpRequest, McpRequestKind, ReplyTx};
use acas_engine::{EngineOp, EngineOutput, EngineResponse, FakeEngine, SimplifyOptions};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, print_canonical};
use eframe::egui;

/// An app with the scripted engine and the app end of an MCP request channel.
fn app_with_channel(responses: Vec<EngineResponse>) -> (App<FakeEngine>, mpsc::Sender<McpRequest>) {
    let (tx, rx) = mpsc::channel();
    let app = AkinoApp::with_engine(FakeEngine::with_responses(responses))
        .expect("app")
        .with_mcp_requests(rx);
    (harness(app), tx)
}

/// [`app_with_channel`] with the preference that sends each expression whole, for a script that
/// has one answer per request.
fn app_with_channel_whole(
    responses: Vec<EngineResponse>,
) -> (App<FakeEngine>, mpsc::Sender<McpRequest>) {
    let (tx, rx) = mpsc::channel();
    let app = AkinoApp::with_engine(FakeEngine::with_responses(responses))
        .expect("app")
        .with_config(whole_order_config())
        .with_mcp_requests(rx);
    (harness(app), tx)
}

/// An app with the scripted engine and both windowed MCP channels: the app end of the request
/// channel, the request sender, and the notify (session-change ping) receiver.
fn app_with_channels(
    responses: Vec<EngineResponse>,
) -> (
    App<FakeEngine>,
    mpsc::Sender<McpRequest>,
    mpsc::Receiver<()>,
) {
    let (tx, rx) = mpsc::channel();
    let (notify_tx, notify_rx) = mpsc::channel();
    let app = AkinoApp::with_engine(FakeEngine::with_responses(responses))
        .expect("app")
        .with_mcp_requests(rx)
        .with_mcp_notify(notify_tx);
    (harness(app), tx, notify_rx)
}

/// Sends one request with a fresh reply channel and returns the reply receiver.
fn send(tx: &mpsc::Sender<McpRequest>, kind: McpRequestKind) -> mpsc::Receiver<McpReply> {
    let (rtx, rrx) = mpsc::channel();
    tx.send(McpRequest {
        kind,
        reply: ReplyTx(Arc::new(rtx)),
    })
    .expect("send");
    rrx
}

/// Parses `text` in the default context.
fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// Waits for the reply on `rrx`.
fn await_reply(rrx: mpsc::Receiver<McpReply>) -> McpReply {
    rrx.recv_timeout(Duration::from_secs(10))
        .expect("the request is answered")
}

#[test]
fn an_append_request_lands_as_an_entry_and_is_answered() {
    let (mut h, tx) = app_with_channel(vec![]);
    let rrx = send(
        &tx,
        McpRequestKind::Append {
            text: "38*42".to_owned(),
        },
    );
    h.run_steps(2);
    match await_reply(rrx) {
        McpReply::Text(Ok(text)) => {
            assert!(text.contains("#1"), "{text}");
            assert!(text.contains("38*42"), "{text}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(h.state().session().entries().len(), 1, "the entry landed");
}

#[test]
fn a_session_change_pings_the_notify_channel_and_a_quiet_frame_does_not() {
    let (mut h, tx, notify) = app_with_channels(vec![]);
    // Frames with no session change send no ping.
    h.run_steps(2);
    assert!(notify.try_recv().is_err(), "no ping without a change");
    let rrx = send(
        &tx,
        McpRequestKind::Append {
            text: "38*42".to_owned(),
        },
    );
    h.run_steps(2);
    let _ = await_reply(rrx);
    // The append moved the session revision, so a frame pinged the server thread's notify
    // channel — that ping becomes the client's `notifications/resources/updated`.
    notify
        .recv_timeout(Duration::from_secs(10))
        .expect("a ping after the append");
    // Drain any further pings from the frames above, then a frame with no change sends none.
    while notify.try_recv().is_ok() {}
    h.run_steps(2);
    assert!(notify.try_recv().is_err(), "no ping on a quiet frame");
}

#[test]
fn a_run_op_request_runs_on_the_app_engine_and_answers() {
    let (mut h, tx) = app_with_channel_whole(vec![Ok(EngineOutput {
        results: vec![typed("5*x")],
        note: None,
        warning: None,
    })]);
    let rrx = send(
        &tx,
        McpRequestKind::RunOp {
            expr: "2x+3x".to_owned(),
            op: McpOp::Simplify {
                options: SimplifyOptions::default(),
            },
            command: "simplify".to_owned(),
            time_limit_ms: 60_000,
            order: None,
            transient: false,
        },
    );
    h.run_steps(2);
    settle(&mut h);
    h.run_steps(2);
    match await_reply(rrx) {
        McpReply::Engine {
            response: Ok(output),
            ..
        } => {
            assert_eq!(print_canonical(&output.results[0]), "5*x");
        }
        other => panic!("{other:?}"),
    }
    // The job went through the app's own engine host, with the request's time limit.
    let requests = h.state().requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(
        matches!(requests[0].op, EngineOp::Simplify { .. }),
        "{requests:?}"
    );
    assert_eq!(requests[0].time_limit_ms, 60_000, "{requests:?}");
    // A successful result lands as a session entry, as in the headless server.
    assert_eq!(h.state().session().entries().len(), 1, "the result landed");
}

#[test]
fn a_cancel_run_request_is_answered() {
    let (mut h, tx) = app_with_channel(vec![]);
    let rrx = send(&tx, McpRequestKind::CancelRun);
    h.run_steps(2);
    match await_reply(rrx) {
        McpReply::Text(Ok(text)) => assert_eq!(text, "cancelled"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_mcp_request_clears_the_welcome_screen() {
    let (tx, rx) = mpsc::channel();
    let app = AkinoApp::with_engine(FakeEngine::new())
        .expect("app")
        .with_welcome()
        .with_mcp_requests(rx);
    let mut h = harness(app);
    assert!(h.state().welcome(), "the welcome screen starts shown");
    let rrx = send(
        &tx,
        McpRequestKind::Append {
            text: "1".to_owned(),
        },
    );
    h.run_steps(2);
    let _ = await_reply(rrx);
    assert!(
        !h.state().welcome(),
        "MCP activity clears the welcome screen"
    );
}

#[test]
fn a_parse_error_request_is_answered_with_the_error() {
    let (mut h, tx) = app_with_channel(vec![]);
    let rrx = send(
        &tx,
        McpRequestKind::Append {
            text: "2+".to_owned(),
        },
    );
    h.run_steps(2);
    match await_reply(rrx) {
        McpReply::Text(Err(message)) => assert!(!message.is_empty(), "{message}"),
        other => panic!("{other:?}"),
    }
    assert!(h.state().session().entries().is_empty(), "nothing landed");
}

// ---------------------------------------------------------------- display detection

#[test]
fn display_detection_follows_the_environment() {
    if cfg!(windows) {
        // A GUI-subsystem program always has a display on Windows.
        assert!(acas_app::mcp::display_available_in(None, None));
        return;
    }
    assert!(acas_app::mcp::display_available_in(
        Some(OsStr::new("wayland-0")),
        None
    ));
    assert!(acas_app::mcp::display_available_in(
        None,
        Some(OsStr::new(":0"))
    ));
    assert!(!acas_app::mcp::display_available_in(None, None));
}

#[test]
fn a_screenshot_request_with_an_unknown_target_is_answered_with_an_error() {
    let (mut h, tx) = app_with_channel(vec![]);
    let rrx = send(
        &tx,
        McpRequestKind::Screenshot {
            target: "menu".to_owned(),
        },
    );
    h.run_steps(2);
    match await_reply(rrx) {
        McpReply::Text(Err(err)) => assert!(err.contains("unknown screenshot target"), "{err}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_screenshot_of_the_hidden_plot_pane_is_answered_with_an_error() {
    let (mut h, tx) = app_with_channel(vec![]);
    let rrx = send(
        &tx,
        McpRequestKind::Screenshot {
            target: "plot".to_owned(),
        },
    );
    h.run_steps(2);
    match await_reply(rrx) {
        McpReply::Text(Err(err)) => assert!(err.contains("hidden"), "{err}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_screenshot_starts_a_shot_and_a_second_request_reports_it_pending() {
    let (mut h, tx) = app_with_channel(vec![]);
    let first = send(
        &tx,
        McpRequestKind::Screenshot {
            target: "window".to_owned(),
        },
    );
    h.run_steps(2);
    // kittest has no renderer, so the shot stays pending and no reply comes yet.
    assert!(
        first.recv_timeout(Duration::from_millis(300)).is_err(),
        "the first screenshot is pending, not answered"
    );
    let second = send(
        &tx,
        McpRequestKind::Screenshot {
            target: "window".to_owned(),
        },
    );
    h.run_steps(2);
    match await_reply(second) {
        McpReply::Text(Err(err)) => assert!(err.contains("already"), "{err}"),
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------- a window that is not shown

/// The app behind `eframe::App::logic` alone, which is all eframe runs for a window that is
/// not shown: no frame is ever drawn.
struct Hidden {
    app: AkinoApp<FakeEngine>,
    ctx: egui::Context,
    frame: eframe::Frame,
}

impl Hidden {
    fn new(responses: Vec<EngineResponse>) -> (Self, mpsc::Sender<McpRequest>) {
        let (tx, rx) = mpsc::channel();
        let app = AkinoApp::with_engine(FakeEngine::with_responses(responses))
            .expect("app")
            .with_config(whole_order_config())
            .with_mcp_requests(rx);
        let hidden = Self {
            app,
            ctx: egui::Context::default(),
            frame: eframe::Frame::_new_kittest(),
        };
        (hidden, tx)
    }

    /// One wake-up of the hidden window with `input`; returns the commands it sends the window.
    fn wake(&mut self, input: &egui::RawInput) -> Vec<egui::ViewportCommand> {
        let (app, frame) = (&mut self.app, &mut self.frame);
        self.ctx
            .run_logic(input, |ctx| eframe::App::logic(app, ctx, frame))
            .viewport_commands
            .into_values()
            .flatten()
            .collect()
    }
}

/// An append request for `text`.
fn append(text: &str) -> McpRequestKind {
    McpRequestKind::Append {
        text: text.to_owned(),
    }
}

#[test]
fn a_hidden_window_answers_a_request() {
    let (mut hidden, tx) = Hidden::new(vec![]);
    let rrx = send(&tx, append("38*42"));
    hidden.wake(&egui::RawInput::default());
    match rrx.try_recv() {
        Ok(McpReply::Text(Ok(text))) => assert!(text.contains("38*42"), "{text}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(hidden.app.session().entries().len(), 1, "the entry landed");
}

#[test]
fn a_hidden_window_delivers_an_engine_reply() {
    let (mut hidden, tx) = Hidden::new(vec![Ok(EngineOutput {
        results: vec![typed("5*x")],
        note: None,
        warning: None,
    })]);
    let rrx = send(
        &tx,
        McpRequestKind::RunOp {
            expr: "2x+3x".to_owned(),
            op: McpOp::Simplify {
                options: SimplifyOptions::default(),
            },
            command: "simplify".to_owned(),
            time_limit_ms: 60_000,
            order: None,
            transient: false,
        },
    );
    let start = std::time::Instant::now();
    let reply = loop {
        hidden.wake(&egui::RawInput::default());
        if let Ok(reply) = rrx.try_recv() {
            break reply;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no reply");
        std::thread::sleep(Duration::from_millis(2));
    };
    assert!(
        matches!(
            reply,
            McpReply::Engine {
                response: Ok(_),
                ..
            }
        ),
        "{reply:?}"
    );
}

#[test]
fn closing_a_hidden_window_with_unsaved_entries_is_held_back() {
    let (mut hidden, tx) = Hidden::new(vec![]);
    let _rrx = send(&tx, append("1"));
    hidden.wake(&egui::RawInput::default());
    let mut close = egui::RawInput::default();
    close
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let commands = hidden.wake(&close);
    assert!(
        commands.contains(&egui::ViewportCommand::CancelClose),
        "{commands:?}"
    );
    assert!(!hidden.app.quitting());
}
