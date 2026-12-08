//! The session's plot (implementation-plan P7.8; ADR 0028 §2, §3, §7–9): the curves, which are
//! part of the document and undoable, and the view and the pane's place, which are saved but
//! not undone. The plot's methods on [`crate::session::Session`] live in session.rs, next to
//! the fields they touch.

use acas_expr::Expr;

use crate::entry::EntryId;

/// One curve of the plot: a copy of the plotted expression, as written with definitions
/// expanded (ADR 0028 §1–2). Later edits of its source entry or of a definition leave it
/// unchanged. Its kind (explicit, parametric, implicit) is not stored: it is classified again
/// from `expr`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Curve {
    /// The expression to plot.
    pub expr: Expr,
    /// The entry it was plotted from, for the legend; `None` when it came from no entry.
    pub source: Option<EntryId>,
    /// A parametric curve's parameter range `(min, max)`, as typed (`-pi`, `pi`).
    pub range: Option<(Expr, Expr)>,
}

/// The visible region and the pane options, in data coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotView {
    /// The horizontal range `(min, max)`.
    pub x: (f64, f64),
    /// The vertical range `(min, max)`.
    pub y: (f64, f64),
    /// Whether one unit is as long on both axes.
    pub lock_aspect: bool,
    /// Whether the grid is drawn.
    pub grid: bool,
}

impl PlotView {
    /// Whether the view can be drawn and moved (ADR 0030 §5): on each axis both bounds and
    /// the span are finite, `min < max`, and the span is at least `1e-12` times the larger
    /// bound's size, so a pixel step is still a change in `f64`.
    pub fn is_usable(&self) -> bool {
        usable_range(self.x) && usable_range(self.y)
    }
}

/// One axis of [`PlotView::is_usable`].
fn usable_range((min, max): (f64, f64)) -> bool {
    let span = max - min;
    min.is_finite()
        && max.is_finite()
        && span.is_finite()
        && min < max
        && span >= 1e-12 * min.abs().max(max.abs())
}

impl Default for PlotView {
    /// −5..5 on both axes, with the aspect lock and a grid (Decided, owner 2026-12-09).
    fn default() -> Self {
        Self {
            x: (-5.0, 5.0),
            y: (-5.0, 5.0),
            lock_aspect: true,
            grid: true,
        }
    }
}

/// Where the plot pane is shown (ADR 0028 §3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanePlace {
    /// Right of the entry list.
    Beside,
    /// Below the entry list.
    Under,
    /// Not shown (a new session).
    #[default]
    Hidden,
}
