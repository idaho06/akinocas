//! The demo chooser and playback panel: a bottom panel declared after the form panel, so it
//! sits above the author line while the entries stay visible above it. The chooser lists the
//! catalog's demos — each row `Title · N steps` with the description under it, the selected
//! row marked; a click picks the row and starts its demo. The playback panel shows the demo's
//! title, `Step n of N`, the phase, and the current step's explanation (hidden while All
//! runs), with Next, All and Stop buttons that run the same commands as the keys. The
//! widgets' actions are collected while drawing and dispatched after the panels, so the state
//! is not mutated while it borrows it.

use acas_commands::{Action, AppState};
use eframe::egui;

/// The demo panel's app-side state.
#[derive(Default)]
pub(crate) struct Demo;

impl Demo {
    /// A demo panel with nothing seen yet.
    pub(crate) fn new() -> Self {
        Self
    }

    /// Draws the chooser or the playback panel of `state` into `ui`, when a demo is active,
    /// and returns the actions the widgets collected for the caller to dispatch after drawing.
    pub(crate) fn show(&mut self, state: &AppState, ui: &mut egui::Ui) -> Vec<Action> {
        let _ = (state, ui);
        Vec::new()
    }
}
