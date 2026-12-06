//! The entry list (P2.8): every session entry as one row of the central panel — `#n:` followed by
//! its typeset formula, or by the comment text for a comment — in a scroll area, the highlighted
//! row marked and scrolled into view. In Select mode the mark is the selected part's background
//! inside the highlighted row's formula (not the whole row, as Derive did), and the list also
//! scrolls sideways, so the selected part is scrolled into view however far right it is.
//!
//! Per-frame cost (P6.9): each entry's formula is laid out at most once per selection (the
//! painter's layout cache), the row heights and widths come from those cached layouts, and only
//! the rows intersecting the viewport are painted (`ScrollArea::show_viewport`), so a repaint's
//! work does not grow with the session beyond the row bookkeeping.

use std::collections::HashMap;
use std::sync::Arc;

use acas_commands::{AppState, Mode};
use acas_expr::{Expr, Path, print_canonical};
use acas_render::DisplayList;
use acas_session::{Body, Entry};
use eframe::egui;

use crate::app::FormulaPainter;
use crate::paint::{PaintColors, selection_rect};

/// The entry list's cached view state (P6.9): the `#n:` label metrics and the plain-text
/// contents' widths by position `n`, so a row's height and width are computed without laying
/// its contents out again.
pub(crate) struct EntryRows {
    /// The label metrics by position, laid out on first use.
    labels: HashMap<usize, LabelMetrics>,
    /// The plain-text contents' width by position (a comment, or a formula whose layout
    /// failed), laid out on first use.
    texts: HashMap<usize, f32>,
}

/// The metrics of a `#n:` label galley: the baseline's distance from the galley's top, the
/// galley's height and the galley's width.
#[derive(Clone, Copy)]
struct LabelMetrics {
    /// The baseline's distance from the galley's top.
    ascent: f32,
    /// The galley's height.
    height: f32,
    /// The galley's width.
    width: f32,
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

/// What the entry list last scrolled to, so it scrolls only when that changes and the mouse
/// wheel stays free otherwise.
pub(crate) struct ScrolledTo {
    /// The last highlighted row scrolled into view.
    row: Option<usize>,
    /// The last (row, selection) whose selected part was scrolled into view.
    part: Option<(usize, Path)>,
}

impl ScrolledTo {
    /// Nothing scrolled to yet.
    pub(crate) fn new() -> Self {
        Self {
            row: None,
            part: None,
        }
    }
}

impl EntryRows {
    /// An empty label cache.
    pub(crate) fn new() -> Self {
        Self {
            labels: HashMap::new(),
            texts: HashMap::new(),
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
            width: galley.size().x,
        };
        self.labels.insert(n, metrics);
        metrics
    }

    /// The width of `entry`'s plain-text contents (a comment, or a formula whose layout
    /// failed), laid out once per position.
    fn text_width(&mut self, ui: &egui::Ui, entry: &Entry, n: usize) -> f32 {
        if let Some(width) = self.texts.get(&n) {
            return *width;
        }
        let font = egui::TextStyle::Body.resolve(ui.style());
        let text = match &entry.body {
            Body::Comment(text) => text.clone(),
            Body::Expr(expr) => print_canonical(expr),
        };
        let galley = ui
            .painter()
            .layout_no_wrap(text, font, egui::Color32::PLACEHOLDER);
        let width = galley.size().x;
        self.texts.insert(n, width);
        width
    }
}

/// Draws the entry list into `ui` from the app `state`, painting only the rows the viewport
/// shows. The highlighted entry's formula is laid out at the state's selection (every other
/// entry's at none), so in Select mode the selected part carries the selection background.
pub(crate) fn show(
    state: &AppState,
    scrolled_to: &mut ScrolledTo,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) {
    let entries = state.session.entries();
    let highlight = state.highlighted_position();
    let select_mode = state.mode == Mode::Select;
    let selection = state.selection.as_ref();
    // The rows' geometry and widths, from the cached layouts (every entry is laid out at most
    // once per selection, through the painter) and the cached label metrics.
    let spacing = ui.spacing().item_spacing;
    let mut geoms = Vec::with_capacity(entries.len());
    let mut content_width: f32 = 0.0;
    let mut y = 0.0;
    for (i, entry) in entries.iter().enumerate() {
        let n = i + 1;
        let (height, width) = row_size(
            ui,
            rows,
            painter,
            entry,
            n,
            row_selection(highlight, n, selection),
        );
        geoms.push(RowGeom { top: y, height });
        content_width = content_width.max(width);
        y += height;
        y += spacing.y;
    }
    let total = (y - spacing.y).max(0.0);
    egui::ScrollArea::both()
        .auto_shrink(false)
        .show_viewport(ui, |ui, viewport| {
            // Allocate the whole list, so the scrollbars are right, then paint the visible rows.
            ui.set_height(total);
            ui.set_min_width(content_width);
            let content_top = ui.max_rect().top();
            let content_left = ui.max_rect().min.x;
            // The rows span the whole content, so a row's fill and formula reach the content's
            // right edge, however far the list is scrolled sideways.
            let span = content_width.max(ui.max_rect().width());
            let x_range = egui::Rangef::new(content_left, content_left + span);
            // `viewport` is in content coordinates (from the list's top), like the row geometry;
            // the screen clip rect is not, once the list is scrolled.
            let first = geoms.partition_point(|row| row.bottom() <= viewport.min.y);
            let last = geoms.partition_point(|row| row.top < viewport.max.y);
            ui.skip_ahead_auto_ids(first);
            let mut part_rect: Option<egui::Rect> = None;
            for i in first..last {
                let rect = row_rect(x_range, content_top, geoms[i]);
                let painted = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    entry_row(
                        ui,
                        painter,
                        &entries[i],
                        i + 1,
                        highlight == Some(i + 1),
                        select_mode,
                        row_selection(highlight, i + 1, selection),
                    )
                });
                if highlight == Some(i + 1) {
                    part_rect = painted.inner;
                }
            }
            // Scroll the highlighted row into view when the highlight changes, and the selected
            // part when the selection changes — each only once, in one scroll request.
            let mut target = None;
            if let Some(n) = highlight
                && scrolled_to.row != Some(n)
                && n >= 1
                && n <= entries.len()
            {
                target = Some(row_rect(x_range, content_top, geoms[n - 1]));
                scrolled_to.row = Some(n);
            }
            if let (Some(n), Some(path)) = (highlight, selection) {
                let scrolled = (n, path.clone());
                if scrolled_to.part.as_ref() != Some(&scrolled)
                    && let Some(part) = part_rect
                {
                    target = Some(target.map_or(part, |rect| rect.union(part)));
                    scrolled_to.part = Some(scrolled);
                }
            }
            if let Some(rect) = target {
                ui.scroll_to_rect(rect, None);
            }
        });
}

/// The selection the row at position `n` is laid out with: the app's selection on the
/// highlighted row, `None` on every other row.
fn row_selection(highlight: Option<usize>, n: usize, selection: Option<&Path>) -> Option<&Path> {
    if highlight == Some(n) {
        selection
    } else {
        None
    }
}

/// The screen rect of `row` across `x_range`, with the content's top at `content_top`.
fn row_rect(x_range: egui::Rangef, content_top: f32, row: RowGeom) -> egui::Rect {
    egui::Rect::from_x_y_ranges(x_range, content_top + row.top..=content_top + row.bottom())
}

/// One entry row of the list: `#n:` then the entry's contents, the label on the formula's
/// baseline. A highlighted row is marked per the mode: outside Select mode the row has the
/// selection background and is inked in the selection's text colour (readable on that
/// background); in Select mode the row is not filled and keeps the text ink, so only the
/// selected part is selection-coloured, via its formula's background. Returns the selected
/// part's screen rect, when the row's formula was painted with a selection background.
fn entry_row(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    n: usize,
    highlighted: bool,
    select_mode: bool,
    selection: Option<&Path>,
) -> Option<egui::Rect> {
    let visuals = ui.visuals();
    let mut frame = egui::Frame::NONE;
    let mut colors = PaintColors::from_visuals(visuals);
    if highlighted && !select_mode {
        colors.ink = visuals.selection.stroke.color;
        frame = frame.fill(colors.highlight);
    }
    frame
        .show(ui, |ui| {
            ui.horizontal_top(|ui| row_contents(ui, painter, entry, n, selection, colors))
                .inner
        })
        .inner
}

/// The label and the contents of a row: the typeset formula of an expression, laid out at
/// `selection` (so its selected part carries the selection background), or the comment text as
/// a plain label. Returns the selected part's screen rect, if there is one.
fn row_contents(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    n: usize,
    selection: Option<&Path>,
    colors: PaintColors,
) -> Option<egui::Rect> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label = ui
        .painter()
        .layout_no_wrap(format!("#{n}:"), font, colors.ink);
    match &entry.body {
        Body::Expr(expr) => formula_contents(ui, painter, entry, expr, selection, label, colors),
        // the row's ink, so the text stays readable on the highlight
        Body::Comment(text) => {
            plain_contents(ui, label, egui::RichText::new(text).color(colors.ink));
            None
        }
    }
}

/// The label and a plain text side by side: a comment, or a formula whose layout failed.
fn plain_contents(ui: &mut egui::Ui, label: Arc<egui::Galley>, text: impl Into<egui::WidgetText>) {
    ui.label(label);
    ui.label(text);
}

/// The label and the formula of a row, both pushed down so their baselines meet; if the layout
/// failed (cached), the label and the canonical text. Returns the screen rect of the formula's
/// selection background, when `selection` was laid out into it.
fn formula_contents(
    ui: &mut egui::Ui,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    expr: &Expr,
    selection: Option<&Path>,
    label: Arc<egui::Galley>,
    colors: PaintColors,
) -> Option<egui::Rect> {
    let Some(list) = painter.entry_list(entry, selection) else {
        plain_contents(ui, label, print_canonical(expr));
        return None;
    };
    let label_ascent = baseline_offset(&label);
    let top = baseline_top(&list, label_ascent);
    at_baseline(ui, label_ascent, top, |ui| {
        ui.label(label);
    });
    let origin = at_baseline(ui, list.ascent, top, |ui| {
        painter.paint_list_inline(ui, &list, colors)
    });
    selection_rect(&list, origin)
}

/// The height and width of `entry`'s row (`n` = its 1-based position), laid out at `selection`:
/// the label and the formula share a baseline pushed down to the taller ascent, so the row is
/// that `top` plus the deeper of the two descents, and as wide as the label, the gap and the
/// formula; a comment or a failed layout is a plain text row.
fn row_size(
    ui: &egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    n: usize,
    selection: Option<&Path>,
) -> (f32, f32) {
    let label = rows.label_metrics(ui, n);
    let gap = ui.spacing().item_spacing.x;
    match painter.entry_list(entry, selection) {
        Some(list) => {
            let height =
                baseline_top(&list, label.ascent) + list.descent.max(label.height - label.ascent);
            (height, label.width + gap + list.width)
        }
        None => {
            let height = label
                .height
                .max(ui.text_style_height(&egui::TextStyle::Body));
            let width = label.width + gap + rows.text_width(ui, entry, n);
            (height, width)
        }
    }
}

/// The shared baseline's distance from the row's top: the taller of the formula's and the
/// label's ascents.
fn baseline_top(list: &DisplayList, label_ascent: f32) -> f32 {
    list.ascent.max(label_ascent)
}

/// Runs `child` in a vertical strip pushed down by `top - ascent`, so the child's baseline
/// (at `ascent` from its top) sits `top` points below the row's top.
fn at_baseline<R>(
    ui: &mut egui::Ui,
    ascent: f32,
    top: f32,
    child: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.vertical(|ui| {
        ui.add_space(top - ascent);
        child(ui)
    })
    .inner
}

/// The distance from the top of a one-line `galley` to its baseline: the row's offset plus its
/// first glyph's `pos.y` (the baseline within the row).
fn baseline_offset(galley: &egui::Galley) -> f32 {
    galley.rows.first().map_or(0.0, |row| {
        row.pos.y + row.glyphs.first().map_or(0.0, |g| g.pos.y)
    })
}
