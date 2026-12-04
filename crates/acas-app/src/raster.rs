//! Glyph outlines (skrifa) rasterised to 8-bit coverage masks (tiny-skia) at a physical pixel
//! size (ADR 0016 §3).

use acas_render::MathFont;

/// Where a mask sits relative to its glyph origin, in physical pixels (y down).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphBox {
    /// Mask width.
    pub width: u32,
    /// Mask height.
    pub height: u32,
    /// Offset from the glyph origin (on the baseline) to the mask's left edge.
    pub left: i32,
    /// Offset from the glyph origin to the mask's top edge; negative above the baseline.
    pub top: i32,
}

/// A rasterised glyph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphMask {
    /// Size and placement.
    pub bbox: GlyphBox,
    /// `width * height` coverage values, row-major; 0 = empty, 255 = fully covered.
    pub alpha: Vec<u8>,
}

/// Rasterises glyph `id` of `font` at `px_size` physical pixels per em. `None` for a glyph
/// without ink (a space) or an unknown glyph id.
pub fn rasterize(font: &MathFont, id: u16, px_size: f32) -> Option<GlyphMask> {
    let _ = (font, id, px_size);
    todo!("P2.7a")
}
