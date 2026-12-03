//! Painter B, part 2: placing glyph masks and rules on the physical pixel grid.
//!
//! All inputs and outputs are in egui points; `ppp` is egui's `pixels_per_point`. Rects are
//! `[min_x, min_y, width, height]`.

use crate::raster::GlyphMask;

/// Where to draw `mask` for a glyph whose origin is at `(x, y)`: the origin is snapped to the
/// nearest physical pixel, then the mask is placed 1:1 (one texel per physical pixel).
pub fn mask_rect(x: f32, y: f32, mask: &GlyphMask, ppp: f32) -> [f32; 4] {
    let _ = (x, y, mask, ppp);
    todo!("S3.5")
}

/// A rule (fraction bar, overbar) or background snapped to the physical pixel grid: each edge
/// rounded to the nearest physical pixel, but never thinner or narrower than one physical pixel.
pub fn snap_rect(x: f32, y: f32, w: f32, h: f32, ppp: f32) -> [f32; 4] {
    let _ = (x, y, w, h, ppp);
    todo!("S3.5")
}
