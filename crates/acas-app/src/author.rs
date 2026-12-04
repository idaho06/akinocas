//! The author line (P2.8): the text field in the bottom panel, with the live preview of the
//! current text below it — typeset when it parses, the parse error with its hint when it does
//! not.

use eframe::egui;

use crate::app::{AUTHOR_ID, AkinoApp};

/// Draws the author line into `ui`: the single-line text field (full width, focused as
/// `egui::Id::unique(AUTHOR_ID)` in Author mode), and below it the preview of the current text
/// when it is not blank.
pub(crate) fn show(app: &mut AkinoApp, ui: &mut egui::Ui) {
    ui.add(
        egui::TextEdit::singleline(app.author_mut())
            .id(egui::Id::unique(AUTHOR_ID))
            .desired_width(f32::INFINITY)
            .hint_text("Enter: append · Esc: cancel"),
    );
    if app.author_text().trim().is_empty() {
        return;
    }
    match app.parse_author() {
        Ok(expr) => app.paint_expr(ui, &expr),
        Err(err) => {
            ui.label(err.kind.to_string());
            if let Some(hint) = err.hint {
                ui.label(hint.to_string());
            }
        }
    }
}
