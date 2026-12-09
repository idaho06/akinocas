//! The entry list (P2.8): every session entry as one row of the central panel — `#n:` followed by
//! its typeset formula, or by the comment text for a comment — in a scroll area, the highlighted
//! row marked and scrolled into view. In Select mode the mark is the selected part's background
//! inside the highlighted row's formula (not the whole row, as Derive did), and the list also
//! scrolls sideways, so the selected part is scrolled into view however far right it is.
//!
//! Per-frame cost (P6.9): each entry's formula is laid out at most once per selection (the
//! painter's layout cache), its ink box measured at most once per zoom (`EntryRows`), the row
//! heights and widths come from those cached values, and only the rows intersecting the
//! viewport are painted (`ScrollArea::show_viewport`), so a repaint's work does not grow with
//! the session beyond the row bookkeeping.
//!
//! The mouse (implementation-plan P9.7, the owner's P6.4 live check): a primary click anywhere
//! on a row highlights that entry (`Action::Highlight`), and `Ctrl`/`Cmd` + the mouse wheel
//! over the list steps the math zoom (`view.zoom_in`/`view.zoom_out`, one command per wheel
//! event). Both are collected while drawing and returned as actions, so the caller dispatches
//! them after the panels.

use std::collections::HashMap;
use std::sync::Arc;

use acas_commands::{Action, AppState, CommandId, Mode};
use acas_expr::{Expr, Path, print_canonical};
use acas_render::DisplayList;
use acas_session::{Body, Entry, EntryId};
use eframe::egui;

use crate::app::FormulaPainter;
use crate::paint::{FormulaBox, PaintColors, selection_rect};

/// The entry list's cached view state (P6.9): the `#n:` label metrics by position, the
/// plain-text contents' widths by entry, and each formula's effective box by (entry,
/// selection, pixels per point, em size), so a row's height, width and placement are computed
/// without laying its contents out — or measuring its ink — again.
pub(crate) struct EntryRows {
    /// The label metrics by position, laid out on first use.
    labels: HashMap<usize, LabelMetrics>,
    /// The plain-text contents' width by entry id (a comment, or a formula whose layout
    /// failed), laid out on first use; ids are stable, so insertions and deletions shifting
    /// the positions do not stale a width.
    texts: HashMap<EntryId, f32>,
    /// The formula boxes by key, measured on first use (through the painter's atlas, so a
    /// repaint rasterises nothing).
    boxes: HashMap<BoxKey, FormulaBox>,
}

/// The cache key of a row's formula box: the entry, the selection its formula is laid out
/// with, and the pixels per point and em size it was measured at (another zoom measures
/// another box).
#[derive(PartialEq, Eq, Hash)]
struct BoxKey {
    /// The entry whose formula is measured.
    entry: EntryId,
    /// The highlighted subexpression, if any.
    selection: Option<Path>,
    /// `pixels_per_point` the box was measured at, as bits (f32 is not `Eq`).
    ppp: u32,
    /// The em size the formula was laid out at, as bits (another zoom measures another box).
    size: u32,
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

/// One row of the list: its position, its highlight state, the mode, the selection its formula
/// is laid out with, and the colours they call for.
struct RowStyle<'a> {
    /// The row's 1-based position (its `#n`).
    n: usize,
    /// The row is the highlighted one.
    highlighted: bool,
    /// Select mode: the mark is the selected part, not the whole row.
    select_mode: bool,
    /// The selection the row's formula is laid out with (only the highlighted row's).
    selection: Option<&'a Path>,
    /// The colours to paint the row with.
    colors: PaintColors,
}

impl<'a> RowStyle<'a> {
    /// The row at position `n`: highlighted when `n` is the highlight, laid out at the app's
    /// selection only when highlighted. Without an active selection (`select_mode` false) the
    /// highlighted row is filled and inked in the selection's colours (readable on the fill);
    /// with one (Select mode, or Author mode entered from Select, ADR 0034) only the selected
    /// part carries the highlight.
    fn new(
        visuals: &egui::Visuals,
        highlight: Option<usize>,
        select_mode: bool,
        selection: Option<&'a Path>,
        n: usize,
    ) -> Self {
        let highlighted = highlight == Some(n);
        let mut colors = PaintColors::from_visuals(visuals);
        if highlighted && !select_mode {
            colors.ink = visuals.selection.stroke.color;
        }
        Self {
            n,
            highlighted,
            select_mode,
            selection: row_selection(highlight, n, selection),
            colors,
        }
    }
}

impl EntryRows {
    /// An empty cache.
    pub(crate) fn new() -> Self {
        Self {
            labels: HashMap::new(),
            texts: HashMap::new(),
            boxes: HashMap::new(),
        }
    }

    /// The entry's laid-out formula at `selection` and its effective box, measured once per
    /// (entry, selection, pixels per point, em size) through `painter` and cached; `None` for a
    /// comment or a failed layout (the layout cache already keeps the failure).
    fn formula(
        &mut self,
        ui: &egui::Ui,
        painter: &mut FormulaPainter<'_>,
        entry: &Entry,
        selection: Option<&Path>,
    ) -> Option<(Arc<DisplayList>, FormulaBox)> {
        let list = painter.entry_list(entry, selection)?;
        let ppp = ui.ctx().pixels_per_point();
        let key = BoxKey {
            entry: entry.id,
            selection: selection.cloned(),
            ppp: ppp.to_bits(),
            size: painter.size_bits(),
        };
        let fm = match self.boxes.get(&key) {
            Some(fm) => *fm,
            None => {
                let fm = painter.formula_box(&list, ppp);
                self.boxes.insert(key, fm);
                fm
            }
        };
        Some((list, fm))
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
    /// failed), laid out once per entry.
    fn text_width(&mut self, ui: &egui::Ui, entry: &Entry) -> f32 {
        if let Some(width) = self.texts.get(&entry.id) {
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
        self.texts.insert(entry.id, width);
        width
    }
}

/// Draws the entry list into `ui` from the app `state`, painting only the rows the viewport
/// shows. The highlighted entry's formula is laid out at the state's selection (every other
/// entry's at none), so in Select mode the selected part carries the selection background.
/// Returns the mouse actions collected while drawing (implementation-plan P9.7): a primary
/// click on a row as `Action::Highlight(n)`, and a `Ctrl`/`Cmd` + wheel step over the list as
/// `view.zoom_in`/`view.zoom_out` — for the caller to dispatch after the panels, so the state
/// is not mutated while the list borrows it.
pub(crate) fn show(
    state: &AppState,
    scrolled_to: &mut ScrolledTo,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) -> Vec<Action> {
    let entries = state.session.entries();
    let highlight = state.highlighted_position();
    // ADR 0034: in Author mode entered from Select the selection is kept, so the part — not
    // the whole row — carries the highlight there too.
    let select_mode = state.mode == Mode::Select || state.selection.is_some();
    let selection = state.selection.as_ref();
    // The rows' geometry and widths, from the cached layouts (every entry is laid out at most
    // once per selection, through the painter) and the cached label metrics.
    let spacing = ui.spacing().item_spacing;
    let mut geoms = Vec::with_capacity(entries.len());
    let mut content_width: f32 = 0.0;
    let mut y = 0.0;
    for (i, entry) in entries.iter().enumerate() {
        let style = RowStyle::new(ui.visuals(), highlight, select_mode, selection, i + 1);
        let (height, width) = row_size(ui, rows, painter, entry, &style);
        geoms.push(RowGeom { top: y, height });
        content_width = content_width.max(width);
        y += height;
        y += spacing.y;
    }
    let total = (y - spacing.y).max(0.0);
    // P9.7: the row the pointer clicked this frame, if any.
    let mut clicked: Option<usize> = None;
    let area = egui::ScrollArea::both()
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
                let style = RowStyle::new(ui.visuals(), highlight, select_mode, selection, i + 1);
                let rect = row_rect(x_range, content_top, geoms[i]);
                let painted = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    entry_row(ui, rows, painter, &entries[i], &style)
                });
                if style.highlighted {
                    part_rect = painted.inner;
                }
                // P9.7: the whole row responds to a primary click — its `#n:` label or its
                // formula alike. `Sense::CLICK` alone (not `Sense::click()`, which is
                // focusable) so the row never steals the keyboard focus, and it senses no
                // drag, so the scroll area's background keeps the drags.
                let response = ui.interact(
                    rect,
                    egui::Id::unique(("entry-row", style.n)),
                    egui::Sense::CLICK,
                );
                if response.clicked() {
                    clicked = Some(style.n);
                }
            }
            // Scroll the highlighted row into view when the highlight changes, and the selected
            // part when the selection changes — each only once, in one scroll request.
            if let Some(rect) = scroll_target(
                scrolled_to,
                highlight,
                selection,
                entries.len(),
                part_rect,
                |n| row_rect(x_range, content_top, geoms[n - 1]),
            ) {
                ui.scroll_to_rect(rect, None);
            }
        });
    let mut actions = Vec::new();
    if let Some(n) = clicked {
        actions.push(Action::Highlight(n));
    }
    actions.extend(ctrl_wheel_zoom(area.inner_rect, ui.ctx()));
    actions
}

/// The `Ctrl`/`Cmd` + mouse wheel over the entry list `rect`, as zoom commands
/// (implementation-plan P9.7, the owner's P6.4 live check): one command per wheel event with a
/// non-zero vertical delta — up/away (`delta.y > 0`) zooms the math in, down/towards out — read
/// from the raw `MouseWheel` events with the command modifier, not from egui's smoothed scroll
/// delta (as the plot pane reads its wheel). egui 0.38's own UI zoom does not react to the
/// wheel — `Options::zoom_with_keyboard` only handles the Cmd+Plus/Minus/0 keys, and nothing
/// applies `zoom_delta()` to the whole UI — so no built-in behaviour needs turning off here.
fn ctrl_wheel_zoom(rect: egui::Rect, ctx: &egui::Context) -> Vec<Action> {
    let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) else {
        return Vec::new();
    };
    if !rect.contains(pointer) {
        return Vec::new();
    }
    let mut actions = Vec::new();
    ctx.input(|i| {
        for event in &i.events {
            if let egui::Event::MouseWheel {
                delta, modifiers, ..
            } = event
                && modifiers.matches_any(egui::Modifiers::COMMAND)
                && delta.y != 0.0
            {
                let id = if delta.y > 0.0 {
                    "view.zoom_in"
                } else {
                    "view.zoom_out"
                };
                actions.push(Action::Run(CommandId::new(id)));
            }
        }
    });
    actions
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

/// The rect to scroll into view this frame, if any, with the scroll memory updated for it: the
/// highlighted row when the highlight changed, unioned with the selected part's rect when the
/// selection changed — each scrolled to only once. `row` maps a 1-based position to its screen
/// rect.
fn scroll_target(
    scrolled_to: &mut ScrolledTo,
    highlight: Option<usize>,
    selection: Option<&Path>,
    entry_count: usize,
    part_rect: Option<egui::Rect>,
    row: impl FnOnce(usize) -> egui::Rect,
) -> Option<egui::Rect> {
    let mut target = None;
    if let Some(n) = highlight
        && scrolled_to.row != Some(n)
        && n >= 1
        && n <= entry_count
    {
        target = Some(row(n));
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
    target
}

/// One entry row of the list: `#n:` then the entry's contents, the label on the formula's
/// baseline, marked per `style`. Returns the selected part's screen rect, when the row's
/// formula was painted with a selection background.
fn entry_row(
    ui: &mut egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    style: &RowStyle<'_>,
) -> Option<egui::Rect> {
    let mut frame = egui::Frame::NONE;
    if style.highlighted && !style.select_mode {
        frame = frame.fill(style.colors.highlight);
    }
    frame
        .show(ui, |ui| {
            ui.horizontal_top(|ui| row_contents(ui, rows, painter, entry, style))
                .inner
        })
        .inner
}

/// The label and the contents of a row: the typeset formula of an expression, laid out at the
/// row's selection (so its selected part carries the selection background), or the comment
/// text as a plain label. Returns the selected part's screen rect, if there is one.
fn row_contents(
    ui: &mut egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    style: &RowStyle<'_>,
) -> Option<egui::Rect> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label = ui
        .painter()
        .layout_no_wrap(format!("#{}:", style.n), font, style.colors.ink);
    match &entry.body {
        Body::Expr(expr) => formula_contents(ui, rows, painter, entry, expr, style, label),
        // the row's ink, so the text stays readable on the highlight
        Body::Comment(text) => {
            plain_contents(ui, label, egui::RichText::new(text).color(style.colors.ink));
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
/// selection background, when the row's selection was laid out into it.
fn formula_contents(
    ui: &mut egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    expr: &Expr,
    style: &RowStyle<'_>,
    label: Arc<egui::Galley>,
) -> Option<egui::Rect> {
    // Phase 6 follow-up (the owner's P6.9 live check): the row is sized and the formula placed
    // from its real ink extent (the glyph boxes, cached in `rows`), not just the reported
    // ascent/descent, so a tall formula fits inside its row's fill.
    let Some((list, fm)) = rows.formula(ui, painter, entry, style.selection) else {
        plain_contents(ui, label, print_canonical(expr));
        return None;
    };
    let label_ascent = baseline_offset(&label);
    let top = fm.ascent.max(label_ascent);
    at_baseline(ui, label_ascent, top, |ui| {
        ui.label(label);
    });
    let origin = at_baseline(ui, fm.ascent, top, |ui| {
        painter.paint_list_inline(ui, &list, fm, style.colors)
    });
    selection_rect(&list, origin)
}

/// The height and width of `entry`'s row, laid out at the row's selection: the label and the
/// formula share a baseline pushed down to the taller ascent, so the row is that `top` plus
/// the deeper of the two descents, and as wide as the label, the gap and the formula; a
/// comment or a failed layout is a plain text row. The formula's ascent and descent are its
/// real ink extent (the glyph boxes, cached in `rows`; see [`crate::paint::formula_box`]), so
/// a tall formula's row contains every glyph it draws.
fn row_size(
    ui: &egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    entry: &Entry,
    style: &RowStyle<'_>,
) -> (f32, f32) {
    let label = rows.label_metrics(ui, style.n);
    let gap = ui.spacing().item_spacing.x;
    let Some((_, fm)) = rows.formula(ui, painter, entry, style.selection) else {
        let height = label
            .height
            .max(ui.text_style_height(&egui::TextStyle::Body));
        let width = label.width + gap + rows.text_width(ui, entry);
        return (height, width);
    };
    let height = fm.ascent.max(label.ascent) + fm.descent.max(label.height - label.ascent);
    (height, label.width + gap + fm.width)
}

/// Runs `child` with its baseline (at `ascent` from its top) `top` points below the row's top.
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

/// The distance from the top of a one-line `galley` to its baseline.
fn baseline_offset(galley: &egui::Galley) -> f32 {
    galley.rows.first().map_or(0.0, |row| {
        row.pos.y + row.glyphs.first().map_or(0.0, |g| g.pos.y)
    })
}
