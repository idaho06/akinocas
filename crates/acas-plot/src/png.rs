//! PNG raster of a plot: the sampled curves drawn into an 8-bit RGBA PNG by tiny-skia, for
//! picture output without a window. The pixel mapping is [`crate::svg::to_pixel`], so the PNG
//! shows the same region as the SVG of the same curves, view and size; like the SVG's paths,
//! emitted coordinates are clamped to a few picture sizes, so a near-pole sample cannot push
//! the stroke far outside the pixmap.

use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, PixmapMut, Stroke, Transform};

use crate::svg::{SvgCurve, clamped_pixel, finite_runs, ticks, to_pixel};
use crate::view::View;

/// The picture size of [`render_png`] when the caller has no preference: 1200×800.
pub const DEFAULT_SIZE: (u32, u32) = (1200, 800);

/// The stroke width of a curve, in pixels.
const CURVE_WIDTH: f32 = 1.5;

/// The stroke width of a grid line and an axis, in pixels.
const LINE_WIDTH: f32 = 1.0;

/// The grid lines' colour, `#dddddd`.
const GRID_RGB: [u8; 3] = [0xdd, 0xdd, 0xdd];

/// The axes' colour, black.
const AXIS_RGB: [u8; 3] = [0x00, 0x00, 0x00];

/// The PNG document of the plot: a white `size` pixmap, then — with `grid` — one grid line
/// per tick (as in [`crate::svg::render`]), the axes when zero is in view, and one stroked
/// polyline run per line curve, in pixel coordinates from [`crate::svg::to_pixel`], each clamped
/// to ±4 × the larger picture side; a dots curve instead fills a disc of radius 3 px at each
/// point whose pixel is finite and inside the pixmap. Tick labels and the legend are not drawn.
/// The bytes are a PNG (`image/png`); a zero or oversized picture is an error.
pub fn render_png(
    curves: &[SvgCurve],
    view: &View,
    size: (u32, u32),
    grid: bool,
) -> Result<Vec<u8>, String> {
    let (w, h) = size;
    if w == 0 || h == 0 {
        return Err(format!("a {w}×{h} picture has a zero side"));
    }
    let mut pixmap =
        Pixmap::new(w, h).ok_or_else(|| format!("a {w}×{h} pixmap cannot be created"))?;
    pixmap.fill(Color::WHITE);
    let (wf, hf) = (f64::from(w), f64::from(h));
    {
        let mut target = pixmap.as_mut();
        if grid {
            let xs = ticks(view.x.0, view.x.1, (w / 80).max(2) as usize);
            let ys = ticks(view.y.0, view.y.1, (h / 40).max(2) as usize);
            for &t in &xs {
                let x = to_pixel(view, size, [t, view.y.0])[0];
                stroke_segment(&mut target, [x, 0.0], [x, hf], GRID_RGB);
            }
            for &t in &ys {
                let y = to_pixel(view, size, [view.x.0, t])[1];
                stroke_segment(&mut target, [0.0, y], [wf, y], GRID_RGB);
            }
        }
        // The axes, when zero is in the other axis' range (ends included).
        if view.y.0 <= 0.0 && 0.0 <= view.y.1 {
            let y = to_pixel(view, size, [0.0, 0.0])[1];
            stroke_segment(&mut target, [0.0, y], [wf, y], AXIS_RGB);
        }
        if view.x.0 <= 0.0 && 0.0 <= view.x.1 {
            let x = to_pixel(view, size, [0.0, 0.0])[0];
            stroke_segment(&mut target, [x, 0.0], [x, hf], AXIS_RGB);
        }
        for curve in curves {
            if curve.dots {
                for polyline in &curve.polylines {
                    for &p in polyline {
                        fill_dot(&mut target, p, view, size, curve.rgb);
                    }
                }
            } else {
                for polyline in &curve.polylines {
                    for run in finite_runs(polyline) {
                        stroke_run(&mut target, run, view, size, curve.rgb);
                    }
                }
            }
        }
    }
    pixmap
        .encode_png()
        .map_err(|e| format!("the pixmap cannot be encoded as PNG: {e}"))
}

/// Strokes the straight segment from `a` to `b` in `rgb` at [`LINE_WIDTH`].
fn stroke_segment(target: &mut PixmapMut, a: [f64; 2], b: [f64; 2], rgb: [u8; 3]) {
    let mut builder = PathBuilder::new();
    builder.move_to(a[0] as f32, a[1] as f32);
    builder.line_to(b[0] as f32, b[1] as f32);
    if let Some(path) = builder.finish() {
        stroke_path(target, &path, rgb, LINE_WIDTH);
    }
}

/// Strokes one finite `run` of a curve in `rgb` at [`CURVE_WIDTH`], in pixel coordinates; a
/// non-finite pixel drops the run, as in the SVG.
fn stroke_run(
    target: &mut PixmapMut,
    run: &[[f64; 2]],
    view: &View,
    size: (u32, u32),
    rgb: [u8; 3],
) {
    let mut builder = PathBuilder::new();
    for (i, &p) in run.iter().enumerate() {
        let Some([px, py]) = clamped_pixel(view, size, p) else {
            return;
        };
        if i == 0 {
            builder.move_to(px as f32, py as f32);
        } else {
            builder.line_to(px as f32, py as f32);
        }
    }
    if let Some(path) = builder.finish() {
        stroke_path(target, &path, rgb, CURVE_WIDTH);
    }
}

/// Strokes `path` in `rgb` at `width`, anti-aliased, with no fill.
fn stroke_path(target: &mut PixmapMut, path: &Path, rgb: [u8; 3], width: f32) {
    let mut paint = Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    paint.anti_alias = true;
    let stroke = Stroke {
        width,
        ..Stroke::default()
    };
    target.stroke_path(path, &paint, &stroke, Transform::default(), None);
}

/// The radius of a dot, in pixels.
const DOT_RADIUS: f32 = 3.0;

/// Fills the disc of radius [`DOT_RADIUS`] px in `rgb` at the pixel of the data point `p`,
/// anti-aliased; a non-finite pixel or one outside the pixmap paints nothing. No line is drawn
/// between the points of a dots curve.
fn fill_dot(target: &mut PixmapMut, p: [f64; 2], view: &View, size: (u32, u32), rgb: [u8; 3]) {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let [px, py] = to_pixel(view, size, p);
    if !px.is_finite() || !py.is_finite() || !(0.0..=w).contains(&px) || !(0.0..=h).contains(&py) {
        return;
    }
    let mut builder = PathBuilder::new();
    builder.push_circle(px as f32, py as f32, DOT_RADIUS);
    if let Some(path) = builder.finish() {
        let mut paint = Paint::default();
        paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
        paint.anti_alias = true;
        target.fill_path(&path, &paint, FillRule::Winding, Transform::default(), None);
    }
}
