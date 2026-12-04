//! The entry list (P2.8): every session entry as one row of the central panel — `#n:` followed by
//! its typeset formula — in a vertical scroll area, the highlighted row marked with the
//! selection background and scrolled into view.

use eframe::egui;

use crate::app::AkinoApp;

/// Draws the entry list into `ui`.
pub(crate) fn show(app: &mut AkinoApp, ui: &mut egui::Ui) {
    let count = app.entry_count();
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            for n in 1..=count {
                app.entry_row(ui, n);
            }
        });
}
