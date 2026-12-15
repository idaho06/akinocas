//! The windowed `--mcp` bridge: whether `--mcp` can open a window (the display check reads the
//! environment once, here), and the threads that feed the app's request channel when it does.

use std::ffi::OsStr;
use std::sync::mpsc::{self, Receiver, Sender};

use acas_commands::McpRequest;
use eframe::egui;

/// Whether a window can open, given the Wayland and X11 display variables: on Windows the
/// GUI-subsystem program always has one; elsewhere a set `WAYLAND_DISPLAY` or `DISPLAY` means
/// the window manager is reachable.
pub fn display_available_in(wayland_display: Option<&OsStr>, x11_display: Option<&OsStr>) -> bool {
    if cfg!(windows) {
        return true;
    }
    wayland_display.is_some() || x11_display.is_some()
}

/// Whether a window can open now: reads `WAYLAND_DISPLAY` and `DISPLAY` from the environment
/// and delegates to [`display_available_in`].
pub fn display_available() -> bool {
    display_available_in(
        std::env::var_os("WAYLAND_DISPLAY").as_deref(),
        std::env::var_os("DISPLAY").as_deref(),
    )
}

/// Forwards every request of `requests` to `app_tx` and asks `ctx` to repaint afterwards.
/// The request is waiting in the app's channel when the window is woken, because egui runs
/// the repaint callback synchronously inside `request_repaint`: an idle window that wakes to
/// an empty channel would sleep again until the next input, leaving the request unanswered.
/// The relay ends when `requests` ends or when the window is gone (`app_tx.send` fails).
pub fn relay_requests(
    requests: Receiver<McpRequest>,
    app_tx: Sender<McpRequest>,
    ctx: &egui::Context,
) {
    for request in requests {
        if app_tx.send(request).is_err() {
            break;
        }
        ctx.request_repaint();
    }
}

/// Starts the windowed `--mcp` mode's server against `ctx` and returns the app end of the
/// request channel for [`crate::app::AkinoApp::with_mcp_requests`] plus the sender for
/// [`crate::app::AkinoApp::with_mcp_notify`]: the server thread forwards every request on a
/// channel, and a relay thread passes it to the returned receiver before asking `ctx` for a
/// repaint — the window repaints on engine replies and input only, so without the nudge an
/// idle window would not drain the channel until the next input. The app pings the returned
/// sender once per frame in which the session revision changed, so subscribed MCP clients
/// get `notifications/resources/updated` for typing in the window too. Both threads end when
/// the process exits after the window closes.
pub fn spawn_windowed_server(ctx: egui::Context) -> (Receiver<McpRequest>, Sender<()>) {
    let (server_tx, forward_rx) = mpsc::channel::<McpRequest>();
    let (notify_tx, notify_rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        // The exit code is irrelevant once the window is up: the thread ends on stdin EOF.
        acas_mcp::serve_stdio_windowed(server_tx, notify_rx);
    });
    let (app_tx, app_rx) = mpsc::channel::<McpRequest>();
    std::thread::spawn(move || {
        relay_requests(forward_rx, app_tx, &ctx);
    });
    (app_rx, notify_tx)
}
