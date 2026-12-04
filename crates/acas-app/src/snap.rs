//! Placing glyph masks and rules on the physical pixel grid (ADR 0016 §3). Inputs and outputs are
//! in egui points; `ppp` is egui's `pixels_per_point`. Rects are `[x, y, width, height]`.

use crate::raster::GlyphBox;

/// Where to draw a mask with box `bbox` for a glyph whose origin is at `(x, y)`: the origin snaps
/// to the nearest physical pixel, then the mask is placed 1:1 (one texel per physical pixel).
pub fn mask_rect(x: f32, y: f32, bbox: &GlyphBox, ppp: f32) -> [f32; 4] {
    let ox = (x * ppp).round();
    let oy = (y * ppp).round();
    [
        (ox + bbox.left as f32) / ppp,
        (oy + bbox.top as f32) / ppp,
        bbox.width as f32 / ppp,
        bbox.height as f32 / ppp,
    ]
}

/// A rule or background snapped to the physical pixel grid: each edge rounds to the nearest
/// physical pixel, but it is never thinner or narrower than one physical pixel.
pub fn snap_rect(x: f32, y: f32, w: f32, h: f32, ppp: f32) -> [f32; 4] {
    let x0 = (x * ppp).round();
    let y0 = (y * ppp).round();
    let mut x1 = ((x + w) * ppp).round();
    let mut y1 = ((y + h) * ppp).round();
    if x1 - x0 < 1.0 {
        x1 = x0 + 1.0;
    }
    if y1 - y0 < 1.0 {
        y1 = y0 + 1.0;
    }
    [x0 / ppp, y0 / ppp, (x1 - x0) / ppp, (y1 - y0) / ppp]
}
