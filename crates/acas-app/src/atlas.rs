//! The glyph atlas (ADR 0016 §3): rasterised masks packed into square coverage pages, cached by
//! (font, glyph id, pixel size). Egui-free; the painter uploads the dirty regions.

use acas_render::MathFont;

use crate::raster::GlyphBox;

/// The cache key: a glyph of a font at a pixel size, rounded to quarter pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    /// The font's display name.
    pub font: &'static str,
    /// Glyph id in the font.
    pub glyph: u16,
    /// The em size in quarter physical pixels.
    pub quarter_px: u32,
}

impl GlyphKey {
    /// The key of glyph `glyph` of `font` at `px_size` physical pixels per em.
    pub fn new(font: &MathFont, glyph: u16, px_size: f32) -> Self {
        let _ = (font, glyph, px_size);
        todo!("P2.7a")
    }
}

/// A rectangle of texels in a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
}

/// Where a glyph's mask is in the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasSlot {
    /// Index into [`GlyphAtlas::pages`].
    pub page: usize,
    /// Left edge of the mask in the page.
    pub x: u32,
    /// Top edge of the mask in the page.
    pub y: u32,
    /// The mask's size and placement relative to the glyph origin.
    pub bbox: GlyphBox,
}

/// One square page of coverage texels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasPage {
    /// Width and height in texels.
    pub size: u32,
    /// `size * size` coverage values, row-major.
    pub alpha: Vec<u8>,
}

/// Glyph masks packed into pages.
#[derive(Debug)]
pub struct GlyphAtlas {
    _private: (),
}

impl GlyphAtlas {
    /// An empty atlas whose pages are `page_size` texels square (larger for a glyph that does not
    /// fit).
    pub fn new(page_size: u32) -> Self {
        let _ = page_size;
        todo!("P2.7a")
    }

    /// The slot of glyph `id` of `font` at `px_size` physical pixels per em, rasterising and
    /// packing it on first use. `None` for a glyph without ink; that answer is cached too.
    pub fn glyph(&mut self, font: &MathFont, id: u16, px_size: f32) -> Option<AtlasSlot> {
        let _ = (font, id, px_size);
        todo!("P2.7a")
    }

    /// How many glyphs were rasterised (cache misses, ink-less glyphs included).
    pub fn rasterized(&self) -> usize {
        todo!("P2.7a")
    }

    /// The pages, in slot order.
    pub fn pages(&self) -> &[AtlasPage] {
        todo!("P2.7a")
    }

    /// The regions changed since the last call, as `(page, rect)`, for uploading; clears them.
    pub fn take_dirty(&mut self) -> Vec<(usize, PixelRect)> {
        todo!("P2.7a")
    }
}
