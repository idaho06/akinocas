//! The entry list (P2.8): every session entry as one row of the central panel — `#n:` followed by
//! its typeset formula, or by the comment text for a comment — in a vertical scroll area, the
//! highlighted row marked with the selection background and scrolled into view.

use std::sync::Arc;

use acas_expr::{Expr, print_canonical};
use acas_session::{Body, Entry};
use eframe::egui;

use crate::app::FormulaPainter;
use crate::paint::PaintColors;

/// Draws the entry list into `ui`.
pub(crate) fn show(
    entries: &[Arc<Entry>],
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
                    entry,
                    i + 1,
                    highlight == Some(i + 1),
                    scrolled_to,
                );
            }
        });
}

/// One entry row of the list: `#n:` then the entry's contents, the label on the formula's
/// baseline. A highlighted row has the selection background, is inked in the selection's text
/// colour (readable on that background) and is scrolled into view when it becomes highlighted.
fn entry_row(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    n: usize,
    highlighted: bool,
    scrolled_to: &mut Option<usize>,
) {
    let visuals = ui.visuals();
    let mut frame = egui::Frame::NONE;
    let mut colors = PaintColors::from_visuals(visuals);
    if highlighted {
        colors.ink = visuals.selection.stroke.color;
        frame = frame.fill(colors.highlight);
    }
    let inner = frame.show(ui, |ui| {
        ui.horizontal_top(|ui| row_contents(ui, painter, entry, n, colors));
    });
    if highlighted && *scrolled_to != Some(n) {
        inner.response.scroll_to_me(None);
        *scrolled_to = Some(n);
    }
}

/// The label and the contents of a row: the typeset formula of an expression, or the comment
/// text as a plain label.
fn row_contents(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    n: usize,
    colors: PaintColors,
) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label = ui
        .painter()
        .layout_no_wrap(format!("#{n}:"), font, colors.ink);
    match &entry.body {
        Body::Expr(expr) => formula_contents(ui, painter, expr, label, colors),
        // the row's ink, so the text stays readable on the highlight
        Body::Comment(text) => {
            plain_contents(ui, label, egui::RichText::new(text).color(colors.ink))
        }
    }
}

/// The label and a plain text side by side: a comment, or a formula whose layout failed.
fn plain_contents(ui: &mut egui::Ui, label: Arc<egui::Galley>, text: impl Into<egui::WidgetText>) {
    ui.label(label);
    ui.label(text);
}

/// The label and the formula of a row, both pushed down so their baselines meet; if the layout
/// fails, the label and the canonical text.
fn formula_contents(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    expr: &Expr,
    label: Arc<egui::Galley>,
    colors: PaintColors,
) {
    let Ok(list) = painter.layout(expr) else {
        plain_contents(ui, label, print_canonical(expr));
        return;
    };
    let label_ascent = baseline_offset(&label);
    let top = list.ascent.max(label_ascent);
    at_baseline(ui, label_ascent, top, |ui| {
        ui.label(label);
    });
    at_baseline(ui, list.ascent, top, |ui| {
        painter.paint_list_inline(ui, &list, colors)
    });
}

/// Runs `child` in a vertical strip pushed down by `top - ascent`, so the child's baseline
/// (at `ascent` from its top) sits `top` points below the row's top.
fn at_baseline(ui: &mut egui::Ui, ascent: f32, top: f32, child: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.add_space(top - ascent);
        child(ui);
    });
}

/// The distance from the top of a one-line `galley` to its baseline: the row's offset plus its
/// first glyph's `pos.y` (the baseline within the row).
fn baseline_offset(galley: &egui::Galley) -> f32 {
    galley.rows.first().map_or(0.0, |row| {
        row.pos.y + row.glyphs.first().map_or(0.0, |g| g.pos.y)
    })
}
