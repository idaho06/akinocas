//! The entry list (P2.8): every session entry as one row of the central panel — `#n:` followed by
//! its typeset formula, or by the comment text for a comment — in a vertical scroll area, the
//! highlighted row marked with the selection background and scrolled into view.
//!
//! Per-frame cost (P6.9): each entry's formula is laid out at most once (the painter's layout
//! cache), the row heights come from those cached layouts, and only the rows intersecting the
//! viewport are painted (`ScrollArea::show_viewport`), so a repaint's work does not grow with
//! the session beyond the row bookkeeping.

use std::collections::HashMap;
use std::sync::Arc;

use acas_expr::{Expr, print_canonical};
use acas_render::DisplayList;
use acas_session::{Body, Entry};
use eframe::egui;

use crate::app::FormulaPainter;
use crate::paint::PaintColors;

/// The entry list's cached view state (P6.9): the `#n:` label metrics by position `n`, so a
/// row's height is computed without laying its label out again.
pub(crate) struct EntryRows {
    /// The label metrics by position, laid out on first use.
    labels: HashMap<usize, LabelMetrics>,
}

/// The metrics of a `#n:` label galley: the baseline's distance from the galley's top and the
/// galley's height.
#[derive(Clone, Copy)]
struct LabelMetrics {
    /// The baseline's distance from the galley's top.
    ascent: f32,
    /// The galley's height.
    height: f32,
}

/// One row's vertical extent in the list's content coordinates.
#[derive(Clone, Copy)]
struct RowGeom {
    /// The row's top, from the content's top.
    top: f32,
    /// The row's height.
    height: f32,
}

impl RowGeom {
    /// The row's bottom, from the content's top.
    fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

impl EntryRows {
    /// An empty label cache.
    pub(crate) fn new() -> Self {
        Self {
            labels: HashMap::new(),
        }
    }

    /// The metrics of the `#n:` label, laid out once per position.
    fn label_metrics(&mut self, ui: &egui::Ui, n: usize) -> LabelMetrics {
        if let Some(metrics) = self.labels.get(&n) {
            return *metrics;
        }
        let font = egui::TextStyle::Body.resolve(ui.style());
        let galley =
            ui.painter()
                .layout_no_wrap(format!("#{n}:"), font, egui::Color32::PLACEHOLDER);
        let metrics = LabelMetrics {
            ascent: baseline_offset(&galley),
            height: galley.size().y,
        };
        self.labels.insert(n, metrics);
        metrics
    }
}

/// Draws the entry list into `ui`, painting only the rows the viewport shows.
pub(crate) fn show(
    entries: &[Arc<Entry>],
    highlight: Option<usize>,
    scrolled_to: &mut Option<usize>,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) {
    // The rows' geometry, from the cached layouts (every entry is laid out at most once, through
    // the painter) and the cached label metrics.
    let spacing = ui.spacing().item_spacing.y;
    let mut geoms = Vec::with_capacity(entries.len());
    let mut y = 0.0;
    for (i, entry) in entries.iter().enumerate() {
        let height = row_height(ui, rows, painter, entry, i + 1);
        geoms.push(RowGeom { top: y, height });
        y += height;
        y += spacing;
    }
    let total = (y - spacing).max(0.0);
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show_viewport(ui, |ui, viewport| {
            // Allocate the whole list, so the scrollbar is right, then paint the visible rows.
            ui.set_height(total);
            let content_top = ui.max_rect().top();
            let x_range = ui.max_rect().x_range();
            // `viewport` is in content coordinates (from the list's top), like the row geometry;
            // the screen clip rect is not, once the list is scrolled.
            let first = geoms.partition_point(|row| row.bottom() <= viewport.min.y);
            let last = geoms.partition_point(|row| row.top < viewport.max.y);
            ui.skip_ahead_auto_ids(first);
            for i in first..last {
                let rect = row_rect(x_range, content_top, geoms[i]);
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    entry_row(ui, painter, &entries[i], i + 1, highlight == Some(i + 1));
                });
            }
            if let Some(n) = highlight
                && *scrolled_to != Some(n)
                && n >= 1
                && n <= entries.len()
            {
                let rect = row_rect(x_range, content_top, geoms[n - 1]);
                ui.scroll_to_rect(rect, None);
                *scrolled_to = Some(n);
            }
        });
}

/// The screen rect of `row` across `x_range`, with the content's top at `content_top`.
fn row_rect(x_range: egui::Rangef, content_top: f32, row: RowGeom) -> egui::Rect {
    egui::Rect::from_x_y_ranges(x_range, content_top + row.top..=content_top + row.bottom())
}

/// One entry row of the list: `#n:` then the entry's contents, the label on the formula's
/// baseline. A highlighted row has the selection background and is inked in the selection's
/// text colour (readable on that background).
fn entry_row(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    n: usize,
    highlighted: bool,
) {
    let visuals = ui.visuals();
    let mut frame = egui::Frame::NONE;
    let mut colors = PaintColors::from_visuals(visuals);
    if highlighted {
        colors.ink = visuals.selection.stroke.color;
        frame = frame.fill(colors.highlight);
    }
    frame.show(ui, |ui| {
        ui.horizontal_top(|ui| row_contents(ui, painter, entry, n, colors));
    });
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
        Body::Expr(expr) => formula_contents(ui, painter, entry, expr, label, colors),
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
/// failed (cached), the label and the canonical text.
fn formula_contents(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    expr: &Expr,
    label: Arc<egui::Galley>,
    colors: PaintColors,
) {
    let Some(list) = painter.entry_list(entry, None) else {
        plain_contents(ui, label, print_canonical(expr));
        return;
    };
    let label_ascent = baseline_offset(&label);
    let top = baseline_top(&list, label_ascent);
    at_baseline(ui, label_ascent, top, |ui| {
        ui.label(label);
    });
    at_baseline(ui, list.ascent, top, |ui| {
        painter.paint_list_inline(ui, &list, colors)
    });
}

/// The height of `entry`'s row (`n` = its 1-based position): the label and the formula share a
/// baseline pushed down to the taller ascent, so the row is that `top` plus the deeper of the
/// two descents; a comment or a failed layout is a plain text row.
fn row_height(
    ui: &egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    n: usize,
) -> f32 {
    let label = rows.label_metrics(ui, n);
    match painter.entry_list(entry, None) {
        Some(list) => {
            baseline_top(&list, label.ascent) + list.descent.max(label.height - label.ascent)
        }
        None => label
            .height
            .max(ui.text_style_height(&egui::TextStyle::Body)),
    }
}

/// The shared baseline's distance from the row's top: the taller of the formula's and the
/// label's ascents.
fn baseline_top(list: &DisplayList, label_ascent: f32) -> f32 {
    list.ascent.max(label_ascent)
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
