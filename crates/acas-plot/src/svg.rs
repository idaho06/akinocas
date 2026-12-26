//! SVG export of the plot: pure text from sampled
//! polylines, the view and the pane's size, so the app only samples and writes the file.
//!
//! The document is `<svg xmlns="http://www.w3.org/2000/svg" width="W" height="H"
//! viewBox="0 0 W H">` on a white `<rect>`, then, in this order:
//! - with `grid`, one `<line class="grid" …/>` per x tick (vertical) and per y tick
//!   (horizontal); the x ticks are `ticks(x.0, x.1, max(W / 80, 2))`, the y ticks
//!   `ticks(y.0, y.1, max(H / 40, 2))`;
//! - the axes: one `<line class="axis" …/>` for the x axis when `0` is in the y range, one for
//!   the y axis when `0` is in the x range (ends included);
//! - one `<text class="tick" …>` per x tick and per y tick, with [`tick_label`]: x labels just
//!   below the x axis, y labels just right of the y axis, or at the bottom and left edges while
//!   an axis is out of view, always inside the picture;
//! - a `<clipPath id="plot">` of the whole picture, and the curves inside
//!   `<g clip-path="url(#plot)">`;
//! - one `<polygon class="region" points="x,y …" fill="#rrggbb" fill-opacity="0.25"/>` per
//!   polygon of each curve's `fills` — a region's filled area — in pixel coordinates from
//!   [`to_pixel`], each clamped like the path coordinates below, every curve's fills before any
//!   curve line so the lines stay visible on top;
//! - one `<path class="curve" d="M x y L x y …" stroke="#rrggbb" fill="none"/>` per run of at
//!   least two consecutive finite points of each polyline of a line curve (a non-finite point
//!   splits the run; a lone point draws nothing), in pixel coordinates from [`to_pixel`], each
//!   clamped to ±4 × the larger picture side so near-pole samples cannot emit huge coordinates;
//! - one `<path class="curve" d="M x y L x y …" stroke="#rrggbb" stroke-dasharray="6 4"
//!   fill="none"/>` per such run of each polyline of a curve's `dashed` — a region's strict
//!   boundaries — after its solid lines;
//! - for a dots curve, one `<circle class="dot" cx="X" cy="Y" r="3" fill="#rrggbb"/>` per point
//!   of every polyline whose pixel is finite and inside the picture (a point outside draws
//!   nothing), in pixel coordinates from [`to_pixel`]; no path is emitted;
//! - one `<text class="legend" fill="#rrggbb">label</text>` per curve with a non-empty label,
//!   in the curves' order.
//!
//! Text is XML-escaped (`&`, `<`, `>`, `"`, `'`). Lines end with `\n`.

use std::fmt::Write as _;

use crate::view::{Polyline, View};

/// The fixed curve palette, in curve order, as RGB triples — the one place the app's plot
/// colours are defined, so an SVG export and a window's pane agree.
pub const PALETTE: &[[u8; 3]] = &[
    [0x42, 0x79, 0xE0], // blue
    [0xE0, 0x51, 0x2E], // red
    [0x2C, 0xA0, 0x2C], // green
    [0x94, 0x6B, 0xC8], // purple
    [0xE0, 0x9F, 0x3E], // orange
    [0x00, 0x9E, 0xD0], // cyan
    [0xD5, 0x5E, 0x00], // vermillion
];

/// The radius of a dot, in pixels — the one the SVG's circles, the PNG's discs and the pane's
/// points all draw with.
pub const DOT_RADIUS: f64 = 3.0;

/// The fill opacity of a region's polygons — the one the SVG's `fill-opacity`, the PNG's fill
/// alpha and the pane's fill colour all draw with.
pub const FILL_OPACITY: f64 = 0.25;

/// The dash pattern of a strict boundary, in pixels: 6 on, 4 off — the one the SVG's
/// `stroke-dasharray` and the PNG's dashes draw with.
pub const DASH: [f32; 2] = [6.0, 4.0];

/// One curve to draw: its sampled polylines (data coordinates), colour and legend label.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgCurve {
    /// The pieces of the curve, as sampled.
    pub polylines: Vec<Polyline>,
    /// The stroke colour.
    pub rgb: [u8; 3],
    /// The legend text; empty for none.
    pub label: String,
    /// Draw each point as a dot, not a line.
    pub dots: bool,
    /// The filled polygons of a region, as sampled; empty for any other curve.
    pub fills: Vec<Polyline>,
    /// The dashed boundaries of a region's strict relations, as sampled; empty for any other
    /// curve.
    pub dashed: Vec<Polyline>,
}

/// The tick positions in `lo..=hi`: the multiples of the smallest step of the form 1, 2 or 5
/// × 10^k that gives at most `max` ticks, in increasing order. Empty when `max` is 0 or the
/// range is empty or not finite. Each tick is `k × step` for an integer `k`, so `0` is exactly
/// zero when it is in range.
pub fn ticks(lo: f64, hi: f64, max: usize) -> Vec<f64> {
    if max == 0 || !lo.is_finite() || !hi.is_finite() || lo >= hi {
        return Vec::new();
    }
    let range = hi - lo;
    let mut k = ((range / max as f64).log10().floor() as i64 - 1).clamp(-320, 300);
    loop {
        let pow = 10f64.powi(k as i32);
        if !pow.is_finite() {
            return Vec::new();
        }
        for m in [1.0, 2.0, 5.0] {
            let step = m * pow;
            if step > 0.0
                && let Some(ts) = multiples(lo, hi, step, max)
            {
                return ts;
            }
        }
        k += 1;
    }
}

/// The multiples of `step` in `lo..=hi` when there are between 1 and `max` of them, or `None`.
/// The tolerance `tol = 1e-9 * step` makes exact ends count, and a tick that falls outside
/// `lo..=hi` only by that tolerance (plus a few ulps of the range) is clamped to the end
/// instead of dropped; `0` is never `-0.0`. The ticks are enumerated by an integer index, so
/// the loop ends even where `n + 1.0 == n` (past 2^53).
fn multiples(lo: f64, hi: f64, step: f64, max: usize) -> Option<Vec<f64>> {
    let tol = 1e-9 * step;
    let n_lo = (lo / step - tol).ceil();
    let n_hi = (hi / step + tol).floor();
    let count = n_hi - n_lo + 1.0;
    if !(1.0..=max as f64).contains(&count) {
        return None;
    }
    let count = count as usize;
    let range = lo.abs().max(hi.abs());
    let mut out = Vec::with_capacity(count.min(4096));
    for i in 0..count {
        let n = n_lo + i as f64;
        let raw = n * step;
        let mut v = if raw == 0.0 { 0.0 } else { raw };
        let slack = tol + 8.0 * f64::EPSILON * range.max(v.abs());
        if v < lo {
            if lo - v > slack {
                continue;
            }
            v = lo;
        } else if v > hi {
            if v - hi > slack {
                continue;
            }
            v = hi;
        }
        out.push(v);
    }
    Some(out)
}

/// A tick's label: `value` with as many decimals as `step` needs (none for a step ≥ 1, one
/// for 0.5 or 0.2, two for 0.05, …), and `0` never shown as `-0`.
pub fn tick_label(value: f64, step: f64) -> String {
    let decimals = if step >= 1.0 {
        0
    } else if step > 0.0 && step.is_finite() {
        (-step.log10() - 1e-9).ceil() as usize
    } else {
        0
    };
    let mut text = format!("{:.*}", decimals, value);
    if text.starts_with('-') && text[1..].parse::<f64>() == Ok(0.0) {
        text.remove(0);
    }
    text
}

/// The pixel position of the data point `p` in a picture of `size` (width, height) showing
/// `view`: `x.0` at the left edge (0), `x.1` at the right (W); `y.1` at the top (0), `y.0` at
/// the bottom (H).
pub fn to_pixel(view: &View, size: (u32, u32), p: [f64; 2]) -> [f64; 2] {
    let px = (p[0] - view.x.0) / (view.x.1 - view.x.0) * size.0 as f64;
    let py = (view.y.1 - p[1]) / (view.y.1 - view.y.0) * size.1 as f64;
    [px, py]
}

/// The x and y ticks of a `size` picture showing `view`: the grid both renderers draw.
pub(crate) fn grid_ticks(view: &View, size: (u32, u32)) -> (Vec<f64>, Vec<f64>) {
    let (w, h) = size;
    (
        ticks(view.x.0, view.x.1, (w / 80).max(2) as usize),
        ticks(view.y.0, view.y.1, (h / 40).max(2) as usize),
    )
}

/// The pixel positions of the x and y axes of a `size` picture showing `view`, each `Some`
/// when zero is in the other axis' range (ends included): the x axis' y pixel, then the
/// y axis' x pixel.
pub(crate) fn axis_pixels(view: &View, size: (u32, u32)) -> (Option<f64>, Option<f64>) {
    let x_axis = (view.y.0 <= 0.0 && 0.0 <= view.y.1).then(|| to_pixel(view, size, [0.0, 0.0])[1]);
    let y_axis = (view.x.0 <= 0.0 && 0.0 <= view.x.1).then(|| to_pixel(view, size, [0.0, 0.0])[0]);
    (x_axis, y_axis)
}

/// The pixel of the data point `p` in a `size` picture showing `view`, when both coordinates
/// are finite and inside the picture; `None` when the point draws nothing.
pub(crate) fn visible_pixel(view: &View, size: (u32, u32), p: [f64; 2]) -> Option<[f64; 2]> {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let [px, py] = to_pixel(view, size, p);
    (px.is_finite() && py.is_finite() && (0.0..=w).contains(&px) && (0.0..=h).contains(&py))
        .then_some([px, py])
}

/// The SVG document of the plot (see the module docs).
pub fn render(curves: &[SvgCurve], view: &View, size: (u32, u32), grid: bool) -> String {
    let (w, h) = size;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">"
    );
    let _ = writeln!(out, "<rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>");
    furniture(&mut out, view, size, grid);
    // The curves are clipped to the picture: a sampler keeps points off the picture.
    let _ = writeln!(
        out,
        "<defs><clipPath id=\"plot\"><rect width=\"{w}\" height=\"{h}\"/></clipPath></defs>"
    );
    let _ = writeln!(out, "<g clip-path=\"url(#plot)\">");
    curve_elements(&mut out, curves, view, size);
    let _ = writeln!(out, "</g>");
    legend(&mut out, curves);
    let _ = writeln!(out, "</svg>");
    out
}

/// Appends the picture's furniture — the grid lines when `grid`, the axes, the tick labels —
/// of a `size` picture showing `view`, in drawing order.
fn furniture(out: &mut String, view: &View, size: (u32, u32), grid: bool) {
    let (w, h) = size;
    let (wf, hf) = (f64::from(w), f64::from(h));
    let (xs, ys) = grid_ticks(view, size);
    // The ticks' pixel positions, shared by the grid lines and the tick labels.
    let x_px: Vec<f64> = xs
        .iter()
        .map(|&t| to_pixel(view, size, [t, view.y.0])[0])
        .collect();
    let y_px: Vec<f64> = ys
        .iter()
        .map(|&t| to_pixel(view, size, [view.x.0, t])[1])
        .collect();
    let (x_axis, y_axis) = axis_pixels(view, size);
    if grid {
        for &x in &x_px {
            line(out, "grid", [x, 0.0], [x, hf], "#dddddd");
        }
        for &y in &y_px {
            line(out, "grid", [0.0, y], [wf, y], "#dddddd");
        }
    }
    if let Some(y) = x_axis {
        line(out, "axis", [0.0, y], [wf, y], "#000000");
    }
    if let Some(x) = y_axis {
        line(out, "axis", [x, 0.0], [x, hf], "#000000");
    }
    // The labels sit beside the axes, as in the pane: x labels just below the x axis,
    // y labels just right of the y axis — or at the picture's bottom and left edges while an
    // axis is out of view — and always inside the picture.
    let axis_y = x_axis.unwrap_or(hf);
    let axis_x = y_axis.unwrap_or(0.0);
    let right = (wf - LABEL_ROOM).max(0.0);
    let x_step = step_of(&xs);
    let x_label_y = (axis_y + 12.0).clamp(12.0, (hf - 2.0).max(12.0));
    for (&t, &x) in xs.iter().zip(&x_px) {
        let label = escape(&tick_label(t, x_step));
        let at = [(x + 2.0).clamp(0.0, right), x_label_y];
        text(out, "tick", at, 10, "#555555", &label);
    }
    let y_step = step_of(&ys);
    let y_label_x = (axis_x + 3.0).clamp(2.0, right.max(2.0));
    for (&t, &y) in ys.iter().zip(&y_px) {
        let label = escape(&tick_label(t, y_step));
        let at = [y_label_x, (y - 2.0).clamp(10.0, (hf - 2.0).max(10.0))];
        text(out, "tick", at, 10, "#555555", &label);
    }
}

/// Appends the curves' elements inside the clip group: every curve's fill polygons first, under
/// all the lines, then one dot per visible point of a dots curve, one path per finite run of a
/// line curve, and one dashed path per finite run of a dashed polyline.
fn curve_elements(out: &mut String, curves: &[SvgCurve], view: &View, size: (u32, u32)) {
    for curve in curves {
        let colour = hex(curve.rgb);
        for polygon in &curve.fills {
            region_polygon(out, polygon, view, size, &colour);
        }
    }
    for curve in curves {
        let colour = hex(curve.rgb);
        if curve.dots {
            for polyline in &curve.polylines {
                for &p in polyline {
                    dot(out, p, view, size, &colour);
                }
            }
        } else {
            for polyline in &curve.polylines {
                for run in finite_runs(polyline) {
                    if let Some(d) = path_d(run, view, size) {
                        path(out, &d, &colour, false);
                    }
                }
            }
        }
        for polyline in &curve.dashed {
            for run in finite_runs(polyline) {
                if let Some(d) = path_d(run, view, size) {
                    path(out, &d, &colour, true);
                }
            }
        }
    }
}

/// Appends one legend `<text class="legend" …>` per curve with a non-empty label, in the
/// curves' order.
fn legend(out: &mut String, curves: &[SvgCurve]) {
    for (row, curve) in curves.iter().filter(|c| !c.label.is_empty()).enumerate() {
        let y = (16 + 14 * row) as f64;
        text(
            out,
            "legend",
            [8.0, y],
            12,
            &hex(curve.rgb),
            &escape(&curve.label),
        );
    }
}

/// Appends one `<line class="…"/>` element from `a` to `b` to `out`.
fn line(out: &mut String, class: &str, a: [f64; 2], b: [f64; 2], stroke: &str) {
    let [x1, y1] = a;
    let [x2, y2] = b;
    let _ = writeln!(
        out,
        "<line class=\"{class}\" x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\" stroke=\"{stroke}\"/>"
    );
}

/// Appends one `<text class="…">body</text>` element at `pos` to `out`.
fn text(out: &mut String, class: &str, pos: [f64; 2], font_size: u32, fill: &str, body: &str) {
    let [x, y] = pos;
    let _ = writeln!(
        out,
        "<text class=\"{class}\" x=\"{x}\" y=\"{y}\" font-size=\"{font_size}\" fill=\"{fill}\">{body}</text>"
    );
}

/// Appends one `<path class="curve" …/>` element to `out`: a curve run stroked in `stroke`,
/// dashed with [`DASH`] when `dashed` — a strict boundary — and solid otherwise.
fn path(out: &mut String, d: &str, stroke: &str, dashed: bool) {
    // The dash attribute of a strict boundary; empty for a solid line.
    let dash = if dashed {
        format!(" stroke-dasharray=\"{} {}\"", DASH[0], DASH[1])
    } else {
        String::new()
    };
    let _ = writeln!(
        out,
        "<path class=\"curve\" d=\"{d}\" stroke=\"{stroke}\" stroke-width=\"1.5\"{dash} fill=\"none\"/>"
    );
}

/// Appends one `<polygon class="region" …/>` element for the data polygon `polygon` to `out`,
/// translucent so the grid shows through; a polygon of fewer than three points or with a
/// non-finite pixel fills nothing and is skipped. The points are pixel coordinates from
/// [`clamped_pixel`], `x,y` pairs separated by spaces; the polygon closes itself.
fn region_polygon(out: &mut String, polygon: &Polyline, view: &View, size: (u32, u32), fill: &str) {
    if polygon.len() < 3 {
        return;
    }
    let mut points = String::new();
    for (i, &p) in polygon.iter().enumerate() {
        let Some([px, py]) = clamped_pixel(view, size, p) else {
            return;
        };
        if i > 0 {
            points.push(' ');
        }
        let _ = write!(points, "{px},{py}");
    }
    let _ = writeln!(
        out,
        "<polygon class=\"region\" points=\"{points}\" fill=\"{fill}\" fill-opacity=\"{FILL_OPACITY}\"/>"
    );
}

/// Appends one `<circle class="dot" …/>` element for the data point `p` when its pixel is
/// finite and inside the picture ([`visible_pixel`]); a point outside the picture draws
/// nothing.
fn dot(out: &mut String, p: [f64; 2], view: &View, size: (u32, u32), fill: &str) {
    let Some([px, py]) = visible_pixel(view, size, p) else {
        return;
    };
    let _ = writeln!(
        out,
        "<circle class=\"dot\" cx=\"{px}\" cy=\"{py}\" r=\"{DOT_RADIUS}\" fill=\"{fill}\"/>"
    );
}

/// The room a tick label keeps from the picture's right edge, in pixels.
const LABEL_ROOM: f64 = 24.0;

/// Curve path coordinates are clamped to `±CLAMP ×` the larger picture side, keeping
/// near-pole samples within a few picture sizes of the picture.
pub(crate) const CLAMP: f64 = 4.0;

/// The distance between consecutive ticks, or `1.0` when there are fewer than two.
fn step_of(ts: &[f64]) -> f64 {
    if ts.len() >= 2 { ts[1] - ts[0] } else { 1.0 }
}

/// The maximal runs of at least two consecutive points of `polyline` whose both coordinates
/// are finite (a non-finite point splits the run).
pub(crate) fn finite_runs(polyline: &Polyline) -> Vec<&[[f64; 2]]> {
    let mut runs = Vec::new();
    let mut start = 0usize;
    for (i, p) in polyline.iter().enumerate() {
        if p[0].is_finite() && p[1].is_finite() {
            continue;
        }
        if i - start >= 2 {
            runs.push(&polyline[start..i]);
        }
        start = i + 1;
    }
    if polyline.len() - start >= 2 {
        runs.push(&polyline[start..]);
    }
    runs
}

/// The `d` attribute of the path through `points` in pixel coordinates (each clamped, see
/// [`clamped_pixel`]), or `None` when a pixel is not finite.
fn path_d(points: &[[f64; 2]], view: &View, size: (u32, u32)) -> Option<String> {
    let mut d = String::new();
    for (i, &p) in points.iter().enumerate() {
        let [px, py] = clamped_pixel(view, size, p)?;
        if i == 0 {
            let _ = write!(d, "M {px} {py}");
        } else {
            let _ = write!(d, " L {px} {py}");
        }
    }
    Some(d)
}

/// The pixel position of `p`, clamped to `±CLAMP ×` the larger picture side, or `None` when a
/// pixel is not finite. A finite but extreme point (a near-pole sample) would otherwise emit
/// a huge coordinate that breaks external rasterizers, and the clipPath hides the clamped part.
pub(crate) fn clamped_pixel(view: &View, size: (u32, u32), p: [f64; 2]) -> Option<[f64; 2]> {
    let bound = CLAMP * f64::from(size.0.max(size.1));
    let [px, py] = to_pixel(view, size, p);
    if !px.is_finite() || !py.is_finite() {
        return None;
    }
    Some([px.clamp(-bound, bound), py.clamp(-bound, bound)])
}

/// The lowercase `#rrggbb` form of `rgb`.
fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// `text` with the XML special characters escaped.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}
