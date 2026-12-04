//! Placing glyph masks and rules on the physical pixel grid (ADR 0016 §3). Inputs and outputs are
//! in egui points; `ppp` is egui's `pixels_per_point`. Rects are `[x, y, width, height]`.

use crate::raster::GlyphBox;

/// Where to draw a mask with box `bbox` for a glyph whose origin is at `(x, y)`: the origin snaps
/// to the nearest physical pixel, then the mask is placed 1:1 (one texel per physical pixel).
pub fn mask_rect(x: f32, y: f32, bbox: &GlyphBox, ppp: f32) -> [f32; 4] {
    let _ = (x, y, bbox, ppp);
    todo!("P2.7a")
}

/// A rule or background snapped to the physical pixel grid: each edge rounds to the nearest
/// physical pixel, but it is never thinner or narrower than one physical pixel.
pub fn snap_rect(x: f32, y: f32, w: f32, h: f32, ppp: f32) -> [f32; 4] {
    let _ = (x, y, w, h, ppp);
    todo!("P2.7a")
}
