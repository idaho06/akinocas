//! The entry list: every session entry as one row of the central panel — `#n:` followed by
//! its typeset formula, or, for a comment, by the comment drawn with its markup (bold,
//! italic, three sizes, centered) and wrapped to the list's visible width, a link shown as
//! its entry's current position label — in a scroll area, the highlighted row marked and
//! scrolled into view. In Select mode the mark is the selected part's background inside the
//! highlighted row's formula (not the whole row), and the list also scrolls sideways, so the
//! selected part is scrolled into view however far right it is.
//!
//! Per-frame cost: each entry's formula is laid out at most once per selection (the
//! painter's layout cache), its ink box measured at most once per zoom (`EntryRows`), a
//! comment parsed and laid out at most once per cache key (the entries revision, the list's
//! visible width, the pixels per point and the colours the job bakes in), the row heights
//! and widths come from those cached values, and only the rows intersecting the viewport are
//! painted (`ScrollArea::show_viewport`), so a repaint's work does not grow with the session
//! beyond the row bookkeeping. A comment's galley is taken from egui's own layout cache each
//! frame it is painted or hit-tested, because egui rebuilds its glyph atlas when the theme
//! changes and a galley laid out before the change draws nothing afterwards.
//!
//! The mouse: a primary click on a row
//! highlights that entry (`Action::Highlight`), except on a comment's live link, which follows
//! it (`Action::FollowLink`); the pointer over a live link is a pointing hand, and the focused
//! link of the highlighted comment is outlined in the row's ink, so the keyboard focus is
//! visible. `Ctrl`/`Cmd` + the mouse wheel over the list steps the math zoom
//! (`view.zoom_in`/`view.zoom_out`, one command per wheel event). The clicks are collected
//! while drawing and returned as actions, so the caller dispatches them after the panels.

use std::collections::HashMap;
use std::collections::hash_map::Entry as MapEntry;
use std::ops::Range;
use std::sync::Arc;

use acas_commands::{Action, AppState, CommandId, Mode};
use acas_expr::{Expr, NumberStyle, Path, print_canonical};
use acas_render::DisplayList;
use acas_session::{Body, Entry, EntryId, Session, parse_comment};
use eframe::egui;

use crate::app::FormulaPainter;
use crate::comment_layout::{CommentColors, CommentLayout, comment_layout};
use crate::paint::{FormulaBox, PaintColors, selection_rect};

/// The entry list's cached view state: the `#n:` label metrics by position, the laid-out
/// comments by entry (each a layout and its galley's size), the widths of the formulas whose
/// layout failed, and each formula's effective box by (entry, selection, pixels per point,
/// em size), so a row's height, width and placement are computed without laying its contents
/// out — or measuring its ink — again.
pub(crate) struct EntryRows {
    /// The label metrics by position, laid out on first use.
    labels: HashMap<usize, LabelMetrics>,
    /// The comments by entry id, each laid out on first use under [`Self::comment_key`] as a
    /// layout (kept for its job and links) and its galley's size.
    comments: HashMap<EntryId, CommentRow>,
    /// The key the comment cache was last laid out under; a moved key clears `comments`.
    comment_key: Option<CommentKey>,
    /// The width of a formula whose layout failed, by entry id, as its canonical text laid out
    /// on first use; an expression is a snapshot, so its text cannot change under a stable id.
    /// Comments are laid out whole in `comments`, not measured here.
    texts: HashMap<EntryId, f32>,
    /// The formula boxes by key, measured on first use (through the painter's atlas, so a
    /// repaint rasterises nothing).
    boxes: HashMap<BoxKey, FormulaBox>,
}

/// A comment laid out for the list: the layout — kept for its job and links, hit-tested
/// against a galley taken from egui each frame and outlined at the focus — and the galley's
/// size, which the geometry pass reads.
struct CommentRow {
    /// The comment as a layout job with its links.
    layout: CommentLayout,
    /// The size of the job laid out at the row's wrap width, measured on first use. The size
    /// does not depend on the font atlas, so it is cached while the galley itself is taken
    /// from egui each frame, because egui rebuilds its glyph atlas when the theme changes.
    size: egui::Vec2,
}

/// The key the laid-out comments are cached under: the entries revision (an edit rewrites a
/// comment's text under a stable id, and a move rewrites its links' position labels), the
/// list's visible inner width (every row's wrap width derives from it), the pixels per
/// point — the floats as bits, which are `Eq` — and the link and dim colours the job bakes
/// in, so a theme change lays the comments out again.
#[derive(PartialEq, Eq)]
struct CommentKey {
    /// The session's entries revision.
    revision: u64,
    /// The list's visible inner width, as bits.
    width: u32,
    /// The pixels per point, as bits.
    ppp: u32,
    /// The hyperlink colour the job bakes into its links.
    link: egui::Color32,
    /// The weak text colour the job bakes into its dead links.
    dim: egui::Color32,
}

/// The narrowest a comment wraps at, in points: a list narrower than this still wraps the
/// text at this width rather than clipping it.
const MIN_COMMENT_WRAP: f32 = 200.0;

/// The cache key of a row's formula box: the entry, the selection its formula is laid out
/// with, the number style it was written in, and the pixels per point and em size it was
/// measured at (another zoom measures another box).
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
    /// The number style the formula was written in — another output base measures another box.
    style: NumberStyle,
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
/// is laid out with, the list's visible inner width a comment wraps within, the focused link
/// of the highlighted comment, and the colours they call for.
struct RowStyle<'a> {
    /// The row's 1-based position (its `#n`).
    n: usize,
    /// The row is the highlighted one.
    highlighted: bool,
    /// Select mode: the mark is the selected part, not the whole row.
    select_mode: bool,
    /// The selection the row's formula is laid out with (only the highlighted row's).
    selection: Option<&'a Path>,
    /// The list's visible inner width, which a comment row wraps within.
    inner_width: f32,
    /// The focused link index of the highlighted comment, outlined on a comment row.
    link_focus: usize,
    /// The colours to paint the row with.
    colors: PaintColors,
}

impl<'a> RowStyle<'a> {
    /// The row at position `n`: highlighted when `n` is the highlight, laid out at the app's
    /// selection only when highlighted. Without an active selection (`select_mode` false) the
    /// highlighted row is filled and inked in the selection's colours (readable on the fill);
    /// with one only the selected
    /// part carries the highlight. `inner_width` is the list's visible inner width, which a
    /// comment row wraps within. `link_focus` is the highlighted comment's focused link index.
    fn new(
        visuals: &egui::Visuals,
        highlight: Option<usize>,
        select_mode: bool,
        selection: Option<&'a Path>,
        n: usize,
        inner_width: f32,
        link_focus: usize,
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
            inner_width,
            link_focus,
            colors,
        }
    }
}

/// What painting a row hands back to the list: the selected part's screen rect, scrolled into
/// view when the selection changes, and — for a comment row — the position its galley was
/// painted at, its links hit-tested against it.
#[derive(Clone, Copy, Default)]
struct RowPaint {
    /// The selected part's screen rect, when the row's formula was painted with a selection
    /// background.
    part: Option<egui::Rect>,
    /// The position a comment row's galley was painted at, for hit-testing its links.
    comment_pos: Option<egui::Pos2>,
}

impl EntryRows {
    /// An empty cache.
    pub(crate) fn new() -> Self {
        Self {
            labels: HashMap::new(),
            comments: HashMap::new(),
            comment_key: None,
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
        let style = painter.style();
        let key = BoxKey {
            entry: entry.id,
            selection: selection.cloned(),
            ppp: ppp.to_bits(),
            size: painter.size_bits(),
            style,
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

    /// The laid-out comment of the entry `id` with the stored text `stored`, wrapped at the
    /// row's wrap width, laid out on first use and cached by id. The whole cache is cleared
    /// when the key moves — the entries revision (an edit changes the text under a stable id,
    /// a move changes the links' labels), the list's visible inner width, the pixels per
    /// point or the colours the job bakes in — so a cached layout never outlives the text,
    /// width, scale or theme it was laid out at. The job's text ink is a placeholder: the
    /// row's ink paints it when the galley is drawn, so the cached layout does not depend on
    /// which row is highlighted. Only the layout and the galley's size are cached; the galley
    /// itself is taken from egui each frame it is painted or hit-tested, because egui
    /// rebuilds its glyph atlas when the theme changes.
    fn comment(
        &mut self,
        ui: &egui::Ui,
        session: &Session,
        id: EntryId,
        stored: &str,
        style: &RowStyle<'_>,
    ) -> &CommentRow {
        let key = CommentKey {
            revision: session.entries_revision(),
            width: style.inner_width.to_bits(),
            ppp: ui.ctx().pixels_per_point().to_bits(),
            link: ui.visuals().hyperlink_color,
            dim: ui.visuals().weak_text_color(),
        };
        if self.comment_key.as_ref() != Some(&key) {
            self.comments.clear();
            self.comment_key = Some(key);
        }
        let label_width = self.label_metrics(ui, style.n).width;
        match self.comments.entry(id) {
            MapEntry::Occupied(occupied) => occupied.into_mut(),
            MapEntry::Vacant(vacant) => {
                let gap = ui.spacing().item_spacing.x;
                let wrap_width = comment_wrap_width(style, label_width, gap);
                let colors = CommentColors {
                    ink: egui::Color32::PLACEHOLDER,
                    link: ui.visuals().hyperlink_color,
                    dim: ui.visuals().weak_text_color(),
                };
                let base_size = egui::TextStyle::Body.resolve(ui.style()).size;
                let layout = comment_layout(
                    &parse_comment(stored),
                    session,
                    base_size,
                    colors,
                    wrap_width,
                );
                let size = ui.painter().layout_job(layout.job.clone()).size();
                vacant.insert(CommentRow { layout, size })
            }
        }
    }

    /// The width of a formula whose layout failed, as its canonical text, laid out once per
    /// entry.
    fn text_width(&mut self, ui: &egui::Ui, id: EntryId, text: String) -> f32 {
        if let Some(width) = self.texts.get(&id) {
            return *width;
        }
        let font = egui::TextStyle::Body.resolve(ui.style());
        let galley = ui
            .painter()
            .layout_no_wrap(text, font, egui::Color32::PLACEHOLDER);
        let width = galley.size().x;
        self.texts.insert(id, width);
        width
    }
}

/// The width a comment wraps at in a row: the list's visible inner width less the row's label
/// and the item gap, at least [`MIN_COMMENT_WRAP`].
fn comment_wrap_width(style: &RowStyle<'_>, label_width: f32, gap: f32) -> f32 {
    (style.inner_width - label_width - gap).max(MIN_COMMENT_WRAP)
}

/// Draws the entry list into `ui` from the app `state`, painting only the rows the viewport
/// shows. The highlighted entry's formula is laid out at the state's selection (every other
/// entry's at none), so in Select mode the selected part carries the selection background. A
/// comment row wraps within the list's visible inner width — what `ui` offers less the scroll
/// bar's allocated width, taken here before the scroll area — so it never scrolls sideways.
/// Returns the mouse actions collected while drawing: a primary click on a row as
/// `Action::Highlight(n)` — on a comment's live link as `Action::FollowLink(target)` instead —
/// and a `Ctrl`/`Cmd` + wheel step over the list as `view.zoom_in`/`view.zoom_out` — for the
/// caller to dispatch after the panels, so the state is not mutated while the list borrows it.
pub(crate) fn show(
    state: &AppState,
    scrolled_to: &mut ScrolledTo,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    ui: &mut egui::Ui,
) -> Vec<Action> {
    let entries = state.session.entries();
    let session = &state.session;
    let highlight = state.highlighted_position();
    // In Author mode entered from Select the selection is kept, so the part — not
    // the whole row — carries the highlight there too.
    let select_mode = state.mode == Mode::Select || state.selection.is_some();
    let selection = state.selection.as_ref();
    // The focused link of the highlighted comment, outlined on its row.
    let focus = focused_link(state);
    // The list's visible inner width, taken before the scroll area: what the panel offers
    // less the width the scroll bar allocates, so a comment wraps within the visible list
    // rather than scrolling sideways.
    let inner_width = ui.available_width() - ui.spacing().scroll.allocated_width();
    // The rows' geometry and widths, from the cached layouts (every entry is laid out at most
    // once per selection, through the painter) and the cached label metrics.
    let spacing = ui.spacing().item_spacing;
    let mut geoms = Vec::with_capacity(entries.len());
    let mut content_width: f32 = 0.0;
    let mut y = 0.0;
    for (i, entry) in entries.iter().enumerate() {
        let style = RowStyle::new(
            ui.visuals(),
            highlight,
            select_mode,
            selection,
            i + 1,
            inner_width,
            focus,
        );
        let (height, width) = row_size(ui, rows, painter, session, entry, &style);
        geoms.push(RowGeom { top: y, height });
        content_width = content_width.max(width);
        y += height;
        y += spacing.y;
    }
    let total = (y - spacing.y).max(0.0);
    // The clicks of this frame: the row to highlight, or a comment's live link to follow.
    let mut clicked: Option<usize> = None;
    let mut followed: Option<EntryId> = None;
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
                let style = RowStyle::new(
                    ui.visuals(),
                    highlight,
                    select_mode,
                    selection,
                    i + 1,
                    inner_width,
                    focus,
                );
                let rect = row_rect(x_range, content_top, geoms[i]);
                let painted = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    entry_row(ui, rows, painter, session, &entries[i], &style)
                });
                if style.highlighted {
                    part_rect = painted.inner.part;
                }
                // The whole row responds to a primary click — its `#n:` label or its
                // formula alike. `Sense::CLICK` alone (not `Sense::click()`, which is
                // focusable) so the row never steals the keyboard focus, and it senses no
                // drag, so the scroll area's background keeps the drags.
                let response = ui.interact(
                    rect,
                    egui::Id::unique(("entry-row", style.n)),
                    egui::Sense::CLICK,
                );
                if response.clicked() {
                    // A click on a live link of a comment row follows the link; a click
                    // anywhere else on the row — a dead `#?` included — only highlights it.
                    let target = response.interact_pointer_pos().and_then(|pointer| {
                        row_link_target(ui, rows, &entries[i], painted.inner.comment_pos, pointer)
                    });
                    if let Some(id) = target {
                        followed = Some(id);
                    } else {
                        clicked = Some(style.n);
                    }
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
    if let Some(target) = followed {
        actions.push(Action::FollowLink(target));
    }
    actions.extend(ctrl_wheel_zoom(area.inner_rect, ui.ctx()));
    actions
}

/// The `Ctrl`/`Cmd` + mouse wheel over the entry list `rect`, as zoom commands
/// One command per wheel event with a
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

/// The focused link index of the highlighted comment: `state.link`'s index while its entry is
/// the highlighted one, and 0 otherwise, so a comment comes back to its first link.
fn focused_link(state: &AppState) -> usize {
    match state.link {
        Some((id, index)) if Some(id) == state.highlight => index,
        _ => 0,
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

/// The screen rectangle of the link with the character range `range` of `galley`, the galley
/// painted at `pos`: from the first character's left edge to the last character's right edge,
/// the height of the row the link is on — a link is short and never wraps, so its start and
/// end cursors sit on one row.
fn link_rect(galley: &egui::Galley, pos: egui::Pos2, range: &Range<usize>) -> egui::Rect {
    let start = galley.pos_from_cursor(egui::text::CCursor::new(range.start));
    let end = galley.pos_from_cursor(egui::text::CCursor::new(range.end));
    egui::Rect::from_min_max(
        pos + egui::vec2(start.min.x, start.min.y),
        pos + egui::vec2(end.max.x, start.max.y),
    )
}

/// The entry of the live link under `pointer`, with the comment `layout`'s `galley` painted at
/// `pos`: the pointer inside a link's character rectangle ([`link_rect`]) and the link live —
/// a dead `#?` has no target. `None` outside every link.
fn link_target_at(
    layout: &CommentLayout,
    galley: &egui::Galley,
    pos: egui::Pos2,
    pointer: egui::Pos2,
) -> Option<EntryId> {
    let mut index = 0;
    while let Some(range) = layout.link_range(index) {
        if link_rect(galley, pos, &range).contains(pointer) {
            return layout.target_at(range.start);
        }
        index += 1;
    }
    None
}

/// The entry a click at `pointer` on `entry`'s row follows: the target of the live link under
/// the pointer, when the row is a comment whose galley was painted at `comment_pos`. The
/// galley is taken from egui's layout cache again, as in [`comment_contents`]. `None` on any
/// other row and anywhere else on a comment row, so such a click only highlights the row.
fn row_link_target(
    ui: &egui::Ui,
    rows: &EntryRows,
    entry: &Entry,
    comment_pos: Option<egui::Pos2>,
    pointer: egui::Pos2,
) -> Option<EntryId> {
    let pos = comment_pos?;
    let Body::Comment(_) = &entry.body else {
        return None;
    };
    let laid = rows.comments.get(&entry.id)?;
    let galley = ui.painter().layout_job(laid.layout.job.clone());
    link_target_at(&laid.layout, &galley, pos, pointer)
}

/// One entry row of the list: `#n:` then the entry's contents, the label on the formula's
/// baseline (top-aligned with a comment's wrapped text), marked per `style`. Returns what the
/// list does with the painted row (see [`RowPaint`]).
fn entry_row(
    ui: &mut egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    session: &Session,
    entry: &Entry,
    style: &RowStyle<'_>,
) -> RowPaint {
    let mut frame = egui::Frame::NONE;
    if style.highlighted && !style.select_mode {
        frame = frame.fill(style.colors.highlight);
    }
    frame
        .show(ui, |ui| {
            ui.horizontal_top(|ui| row_contents(ui, rows, painter, session, entry, style))
                .inner
        })
        .inner
}

/// The label and the contents of a row: the typeset formula of an expression, laid out at the
/// row's selection (so its selected part carries the selection background), or a comment drawn
/// with its markup and wrapped to the row's wrap width. Returns what the list does with the
/// painted row (see [`RowPaint`]).
fn row_contents(
    ui: &mut egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    session: &Session,
    entry: &Entry,
    style: &RowStyle<'_>,
) -> RowPaint {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label = ui
        .painter()
        .layout_no_wrap(format!("#{}:", style.n), font, style.colors.ink);
    match &entry.body {
        Body::Expr(expr) => RowPaint {
            part: formula_contents(ui, rows, painter, entry, expr, style, label),
            comment_pos: None,
        },
        Body::Comment(stored) => RowPaint {
            part: None,
            comment_pos: Some(comment_contents(
                ui, rows, session, entry.id, stored, style, label,
            )),
        },
    }
}

/// The label and a comment side by side, top-aligned: the label, then the comment's galley —
/// its markup drawn, its text wrapped at the row's wrap width, its links as the entries'
/// current position labels. egui lays a centered job's rows out around the galley's own x = 0
/// (the galley's rect reaches negative x), so a centered comment is allocated the whole wrap
/// width and painted at that rect's centre — centred in the wrap width from the label's right
/// gap, without shifting or clipping — while a left-aligned comment is allocated its own size
/// and painted at its top left. The job's text ink is a placeholder, so the row's ink (readable
/// on the highlight fill) paints the text here, whatever the highlight is.
///
/// The galley is taken from egui's own layout cache each frame, because egui rebuilds its
/// glyph atlas when the theme changes and a galley kept across the change draws nothing; egui
/// invalidates its cache with the atlas, so the lookup is cheap and always returns a galley
/// valid for the current frame. The pointer over a live link is a pointing hand. On the
/// highlighted row the focused link (`style.link_focus`, counting all the comment's links in
/// text order) is outlined in the row's ink, painted here rather than laid into the job, so
/// the cached layout stays independent of the focus. Returns the position the galley was
/// painted at, for hit-testing the links.
fn comment_contents(
    ui: &mut egui::Ui,
    rows: &mut EntryRows,
    session: &Session,
    id: EntryId,
    stored: &str,
    style: &RowStyle<'_>,
    label: Arc<egui::Galley>,
) -> egui::Pos2 {
    ui.label(label);
    let laid = rows.comment(ui, session, id, stored, style);
    let galley = ui.painter().layout_job(laid.layout.job.clone());
    let halign = laid.layout.job.halign;
    let wrap_width = laid.layout.job.wrap.max_width;
    let centered = halign == egui::Align::Center;
    let size = if centered {
        egui::vec2(wrap_width, galley.size().y)
    } else {
        galley.size()
    };
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let pos = if centered {
        rect.center_top()
    } else {
        rect.left_top()
    };
    ui.painter().galley(pos, galley.clone(), style.colors.ink);
    // The pointer over a live link is a pointing hand, as over a hyperlink.
    if let Some(pointer) = ui.ctx().input(|i| i.pointer.hover_pos())
        && link_target_at(&laid.layout, &galley, pos, pointer).is_some()
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // The focused link of the highlighted comment is outlined in the row's ink, so the
    // keyboard focus is visible on the row.
    if style.highlighted
        && let Some(range) = laid.layout.link_range(style.link_focus)
    {
        let outline = link_rect(&galley, pos, &range).expand(1.0);
        ui.painter().rect_stroke(
            outline,
            0.0,
            egui::Stroke::new(1.0, style.colors.ink),
            egui::StrokeKind::Middle,
        );
    }
    pos
}

/// The label and a plain text side by side: the canonical text of a formula whose layout
/// failed.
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
    // The row is sized and the formula placed from its real ink extent (the glyph boxes,
    // cached in `rows`), not just the reported ascent/descent, so a tall formula fits inside
    // its row's fill.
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
/// comment is as tall as the taller of its label and its wrapped galley and as wide as the
/// label, the gap and the galley (the galley is already limited to the wrap width, so a
/// comment never causes sideways scrolling); a failed layout is a plain text row. The
/// formula's ascent and descent are its real ink extent (the glyph boxes, cached in `rows`;
/// see [`crate::paint::formula_box`]), so a tall formula's row contains every glyph it draws.
fn row_size(
    ui: &egui::Ui,
    rows: &mut EntryRows,
    painter: &mut FormulaPainter<'_>,
    session: &Session,
    entry: &Entry,
    style: &RowStyle<'_>,
) -> (f32, f32) {
    let label = rows.label_metrics(ui, style.n);
    let gap = ui.spacing().item_spacing.x;
    match &entry.body {
        Body::Comment(stored) => {
            let laid = rows.comment(ui, session, entry.id, stored, style);
            let size = laid.size;
            (label.height.max(size.y), label.width + gap + size.x)
        }
        Body::Expr(expr) => {
            let Some((_, fm)) = rows.formula(ui, painter, entry, style.selection) else {
                // The layout failed (cached): the label and the canonical text.
                let height = label
                    .height
                    .max(ui.text_style_height(&egui::TextStyle::Body));
                let width =
                    label.width + gap + rows.text_width(ui, entry.id, print_canonical(expr));
                return (height, width);
            };
            let height = fm.ascent.max(label.ascent) + fm.descent.max(label.height - label.ascent);
            (height, label.width + gap + fm.width)
        }
    }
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
