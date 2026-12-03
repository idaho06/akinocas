//! Painter B, part 1: glyph outlines (skrifa) rasterized to coverage masks (tiny-skia), cached.
//!
//! Masks are made at **physical** pixel sizes (`size in points × pixels_per_point`), so they can be
//! drawn 1:1 on a pixel-snapped origin.

/// A rasterized glyph: 8-bit coverage, `width` × `height` physical pixels, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphMask {
    pub width: u32,
    pub height: u32,
    /// Offset in physical pixels from the glyph origin (on the baseline) to the mask's left edge.
    pub left: i32,
    /// Offset in physical pixels from the glyph origin to the mask's top edge (y down, so the
    /// top of a glyph above the baseline is negative).
    pub top: i32,
    /// `width * height` coverage values, 0 = empty, 255 = fully covered.
    pub alpha: Vec<u8>,
}

/// Rasterizes glyphs of the three [`crate::FONTS`] and caches the masks by
/// `(font index, glyph id, pixel size in quarter pixels)`.
#[derive(Default)]
pub struct Rasterizer {}

impl Rasterizer {
    /// A rasterizer for the three committed fonts.
    pub fn new() -> Self {
        todo!("S3.5")
    }

    /// The mask of glyph `id` of font `font` (index into [`crate::FONTS`]) at `px_size`
    /// physical pixels per em. `None` for a glyph without ink (e.g. a space), an unknown glyph id
    /// or font index. Results, `None` included, are cached.
    pub fn glyph(&mut self, font: usize, id: u16, px_size: f32) -> Option<&GlyphMask> {
        let _ = (font, id, px_size);
        todo!("S3.5")
    }

    /// How many glyphs were actually rasterized (cache misses) so far.
    pub fn misses(&self) -> usize {
        todo!("S3.5")
    }
}
