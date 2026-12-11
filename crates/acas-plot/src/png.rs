//! PNG raster of a plot: the sampled curves drawn into an 8-bit RGBA PNG by tiny-skia, for
//! picture output without a window. The pixel mapping is [`crate::svg::to_pixel`], so the PNG
//! shows the same region as the SVG of the same curves, view and size; like the SVG's paths,
//! emitted coordinates are clamped to a few picture sizes, so a near-pole sample cannot push
//! the stroke far outside the pixmap.

use crate::svg::SvgCurve;
use crate::view::View;

/// The picture size of [`render_png`] when the caller has no preference: 1200×800.
pub const DEFAULT_SIZE: (u32, u32) = (1200, 800);

/// The PNG document of the plot: a white `size` pixmap, then — with `grid` — one grid line
/// per tick (as in [`crate::svg::render`]), the axes when zero is in view, and one stroked
/// polyline run per curve, in pixel coordinates from [`crate::svg::to_pixel`], each clamped
/// to ±4 × the larger picture side. Tick labels and the legend are not drawn. The bytes are
/// a PNG (`image/png`); a zero or oversized picture is an error.
pub fn render_png(
    curves: &[SvgCurve],
    view: &View,
    size: (u32, u32),
    grid: bool,
) -> Result<Vec<u8>, String> {
    let _ = (curves, view, size, grid);
    todo!()
}
