//! The session's plot: the curves, which are part of the document and undoable, and the view
//! and the pane's place, which are saved but not undone. The plot's methods on
//! [`crate::session::Session`] live in session.rs, next to the fields they touch.

use acas_expr::Expr;

use crate::entry::EntryId;

/// One curve of the plot: a copy of the plotted expression, as written with definitions
/// expanded. Later edits of its source entry or of a definition leave it unchanged. Its kind
/// (explicit, parametric, implicit) is not stored: it is classified again from `expr`. The
/// curve is drawn only where every relation of [`Curve::domain`] holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Curve {
    /// The expression to plot.
    pub expr: Expr,
    /// The entry it was plotted from, for the legend; `None` when it came from no entry.
    pub source: Option<EntryId>,
    /// A parametric curve's parameter range `(min, max)`, as typed (`-pi`, `pi`).
    pub range: Option<(Expr, Expr)>,
    /// The number of points of a discrete parametric curve, drawn as dots, within
    /// [`MIN_DISCRETE`]..=[`MAX_DISCRETE`]; `None` is a continuous curve.
    pub discrete: Option<u32>,
    /// Relations on the curve's variables (`x > 0`, `x <= 3`) that all hold where the curve is
    /// drawn — the bounds the declarations above its source entry give those variables; empty
    /// is no restriction.
    pub domain: Vec<Expr>,
}

/// The smallest discrete point count a curve may hold ([`Curve::discrete`]).
pub const MIN_DISCRETE: u32 = 2;
/// The largest discrete point count a curve may hold ([`Curve::discrete`]).
pub const MAX_DISCRETE: u32 = 10_000;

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
    /// Whether the view can be drawn and moved: on each axis both bounds and the span are
    /// finite, `min < max`, and the span is at least `MIN_ABSOLUTE_SPAN` and at least
    /// `MIN_RELATIVE_SPAN` times the larger bound's size, so a pixel step is still a
    /// change in `f64` however small the bounds are.
    pub fn is_usable(&self) -> bool {
        usable_range(self.x) && usable_range(self.y)
    }
}

/// A span below this is a collapsed pane: no pan or zoom can move it.
const MIN_ABSOLUTE_SPAN: f64 = 1e-12;
/// Below this fraction of the larger bound, a pixel step is not a change in `f64`.
const MIN_RELATIVE_SPAN: f64 = 1e-12;

/// One axis of [`PlotView::is_usable`].
fn usable_range((min, max): (f64, f64)) -> bool {
    let span = max - min;
    min.is_finite()
        && max.is_finite()
        && span.is_finite()
        && min < max
        && span >= MIN_ABSOLUTE_SPAN
        && span >= MIN_RELATIVE_SPAN * min.abs().max(max.abs())
}

impl Default for PlotView {
    /// −5..5 on both axes, with the aspect lock and a grid.
    fn default() -> Self {
        Self {
            x: (-5.0, 5.0),
            y: (-5.0, 5.0),
            lock_aspect: true,
            grid: true,
        }
    }
}

/// Where the plot pane is shown.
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
