//! The status line (P2.9): the bottom-most panel, below the author line, showing the app
//! state's status text — the pending message or the highlighted entry's origin
//! (interaction.md §1).

use eframe::egui;

/// Draws the status line into `ui`: one label with `text`.
pub(crate) fn show(text: &str, ui: &mut egui::Ui) {
    ui.label(text);
}
