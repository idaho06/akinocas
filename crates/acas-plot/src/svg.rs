//! SVG export of the plot (implementation-plan P8.4a; ADR 0029 §13): pure text from sampled
//! polylines, the view and the pane's size, so the app only samples and writes the file.
//!
//! The document is `<svg xmlns="http://www.w3.org/2000/svg" width="W" height="H"
//! viewBox="0 0 W H">` on a white `<rect>`, then, in this order:
//! - with `grid`, one `<line class="grid" …/>` per x tick (vertical) and per y tick
//!   (horizontal); the x ticks are `ticks(x.0, x.1, max(W / 80, 2))`, the y ticks
//!   `ticks(y.0, y.1, max(H / 40, 2))`;
//! - the axes: one `<line class="axis" …/>` for the x axis when `0` is in the y range, one for
//!   the y axis when `0` is in the x range (ends included);
//! - one `<text class="tick" …>` per x tick and per y tick, with [`tick_label`];
//! - one `<path class="curve" d="M x y L x y …" stroke="#rrggbb" fill="none"/>` per run of at
//!   least two consecutive finite points of each polyline (a non-finite point splits the run;
//!   a lone point draws nothing), in pixel coordinates from [`to_pixel`];
//! - one `<text class="legend" fill="#rrggbb">label</text>` per curve with a non-empty label,
//!   in the curves' order.
//!
//! Text is XML-escaped (`&`, `<`, `>`, `"`, `'`). Lines end with `\n`.

use crate::view::{Polyline, View};

/// One curve to draw: its sampled polylines (data coordinates), colour and legend label.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgCurve {
    /// The pieces of the curve, as sampled.
    pub polylines: Vec<Polyline>,
    /// The stroke colour.
    pub rgb: [u8; 3],
    /// The legend text; empty for none.
    pub label: String,
}

/// The tick positions in `lo..=hi`: the multiples of the smallest step of the form 1, 2 or 5
/// × 10^k that gives at most `max` ticks, in increasing order. Empty when `max` is 0 or the
/// range is empty or not finite. Each tick is `k × step` for an integer `k`, so `0` is exactly
/// zero when it is in range.
pub fn ticks(lo: f64, hi: f64, max: usize) -> Vec<f64> {
    let _ = (lo, hi, max);
    todo!("P8.4a")
}

/// A tick's label: `value` with as many decimals as `step` needs (none for a step ≥ 1, one
/// for 0.5 or 0.2, two for 0.05, …), and `0` never shown as `-0`.
pub fn tick_label(value: f64, step: f64) -> String {
    let _ = (value, step);
    todo!("P8.4a")
}

/// The pixel position of the data point `p` in a picture of `size` (width, height) showing
/// `view`: `x.0` at the left edge (0), `x.1` at the right (W); `y.1` at the top (0), `y.0` at
/// the bottom (H).
pub fn to_pixel(view: &View, size: (u32, u32), p: [f64; 2]) -> [f64; 2] {
    let _ = (view, size, p);
    todo!("P8.4a")
}

/// The SVG document of the plot (see the module docs).
pub fn render(curves: &[SvgCurve], view: &View, size: (u32, u32), grid: bool) -> String {
    let _ = (curves, view, size, grid);
    todo!("P8.4a")
}
