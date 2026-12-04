//! The entry list (P2.8): every session entry as one row of the central panel — `#n:` followed by
//! its typeset formula — in a vertical scroll area, the highlighted row marked with the
//! selection background and scrolled into view.

use acas_expr::Expr;
use acas_session::Entry;
use eframe::egui;

use crate::app::FormulaPainter;

/// Draws the entry list into `ui`.
pub(crate) fn show(
    entries: &[Entry],
    highlight: Option<usize>,
    scrolled_to: &mut Option<usize>,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) {
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            for (i, entry) in entries.iter().enumerate() {
                entry_row(
                    ui,
                    painter,
                    &entry.expr,
                    i + 1,
                    highlight == Some(i + 1),
                    scrolled_to,
                );
            }
        });
}

/// One entry row of the list: `#n:` then the typeset formula, on a selection background when
/// highlighted, and scrolled into view then.
fn entry_row(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    expr: &Expr,
    n: usize,
    highlighted: bool,
    scrolled_to: &mut Option<usize>,
) {
    let frame = if highlighted {
        egui::Frame::NONE.fill(ui.visuals().selection.bg_fill)
    } else {
        egui::Frame::NONE
    };
    let inner = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!("#{n}:"));
            painter.paint_expr(ui, expr);
        });
    });
    if highlighted && *scrolled_to != Some(n) {
        inner.response.scroll_to_me(None);
        *scrolled_to = Some(n);
    }
}
