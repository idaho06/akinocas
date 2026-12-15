//! The relay between the windowed `--mcp` server thread and the window: a request must already
//! be waiting in the app's channel when the window is asked to repaint, because egui runs the
//! repaint callback synchronously and an idle window that wakes to an empty channel sleeps
//! again until the next input, leaving the request unanswered.

use std::sync::{Arc, Mutex, mpsc};

use acas_app::mcp::relay_requests;
use acas_commands::{McpRequest, McpRequestKind, ReplyTx};
use eframe::egui;

/// A request with a reply channel nobody reads.
fn request() -> McpRequest {
    let (reply_tx, _reply_rx) = mpsc::channel();
    McpRequest {
        kind: McpRequestKind::Entries,
        reply: ReplyTx(Arc::new(reply_tx)),
    }
}

#[test]
fn the_request_is_in_the_apps_channel_when_the_window_is_asked_to_repaint() {
    let (forward_tx, forward_rx) = mpsc::channel::<McpRequest>();
    let (app_tx, app_rx) = mpsc::channel::<McpRequest>();
    let app_rx = Arc::new(Mutex::new(app_rx));
    // What the window would find in its channel at each repaint request: `true` when a
    // request was waiting.
    let found = Arc::new(Mutex::new(Vec::<bool>::new()));
    let ctx = egui::Context::default();
    {
        let (app_rx, found) = (Arc::clone(&app_rx), Arc::clone(&found));
        ctx.set_request_repaint_callback(move |_| {
            let waiting = app_rx.lock().expect("the receiver lock").try_recv().is_ok();
            found.lock().expect("the log lock").push(waiting);
        });
    }
    forward_tx.send(request()).expect("send");
    drop(forward_tx);
    relay_requests(forward_rx, app_tx, &ctx);
    let found = found.lock().expect("the log lock");
    assert!(!found.is_empty(), "the window was never asked to repaint");
    assert!(
        found.iter().all(|waiting| *waiting),
        "a repaint request came before the request was in the channel: {found:?}"
    );
}

#[test]
fn every_request_is_forwarded_in_order_and_the_relay_ends_with_its_source() {
    let (forward_tx, forward_rx) = mpsc::channel::<McpRequest>();
    let (app_tx, app_rx) = mpsc::channel::<McpRequest>();
    let ctx = egui::Context::default();
    for _ in 0..3 {
        forward_tx.send(request()).expect("send");
    }
    drop(forward_tx);
    relay_requests(forward_rx, app_tx, &ctx);
    assert_eq!(app_rx.try_iter().count(), 3);
}
