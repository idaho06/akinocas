//! The session's plot (implementation-plan P7.8; ADR 0028 §2, §3, §7–9): the curves, which are
//! part of the document and undoable, and the view and the pane's place, which are saved but
//! not undone.

use acas_expr::Expr;

use crate::entry::EntryId;
use crate::error::EditError;
use crate::session::Session;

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

impl Default for PlotView {
    /// −5..5 on both axes, no aspect lock, with a grid (Proposed).
    fn default() -> Self {
        Self {
            x: (-5.0, 5.0),
            y: (-5.0, 5.0),
            lock_aspect: false,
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

impl Session {
    /// The plot's curves, in the order they were added.
    pub fn curves(&self) -> &[Curve] {
        &self.doc.curves
    }

    /// Adds a curve at the end of the plot; undoable.
    pub fn add_curve(&mut self, curve: Curve) {
        self.change(|doc| doc.curves.push(curve));
    }

    /// Removes the curve at `index` (0-based) and returns it; undoable.
    pub fn remove_curve(&mut self, index: usize) -> Result<Curve, EditError> {
        if index >= self.doc.curves.len() {
            return Err(EditError::NoSuchCurve(index));
        }
        let removed = self.doc.curves[index].clone();
        self.change(|doc| {
            doc.curves.remove(index);
        });
        Ok(removed)
    }

    /// Removes every curve; undoable. With no curves it changes nothing and records no undo
    /// step.
    pub fn clear_curves(&mut self) {
        if self.doc.curves.is_empty() {
            return;
        }
        self.change(|doc| doc.curves.clear());
    }

    /// The plot's view.
    pub fn plot_view(&self) -> &PlotView {
        &self.plot_view
    }

    /// Replaces the plot's view; saved but not undone (ADR 0028 §7).
    pub fn set_plot_view(&mut self, view: PlotView) {
        self.plot_view = view;
    }

    /// Where the plot pane is shown.
    pub fn pane(&self) -> PanePlace {
        self.pane
    }

    /// Sets where the plot pane is shown; saved but not undone (ADR 0028 §7).
    pub fn set_pane(&mut self, pane: PanePlace) {
        self.pane = pane;
    }
}
