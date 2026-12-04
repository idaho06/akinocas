//! The glyph atlas (ADR 0016 §3): rasterised masks packed into square coverage pages, cached by
//! (font, glyph id, pixel size). Egui-free; the painter uploads the dirty regions.

use std::collections::HashMap;

use acas_render::MathFont;

use crate::raster::{GlyphBox, rasterize};

/// Texels of padding between packed glyphs.
const PAD: u32 = 1;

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
        Self {
            font: font.name,
            glyph,
            quarter_px: (px_size * 4.0).round() as u32,
        }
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
    page_size: u32,
    cache: HashMap<GlyphKey, Option<AtlasSlot>>,
    rasterized: usize,
    pages: Vec<AtlasPage>,
    /// Next free texel column in the current shelf of the last page.
    shelf_x: u32,
    /// Top texel row of the current shelf of the last page.
    shelf_y: u32,
    /// Height of the tallest glyph in the current shelf.
    shelf_h: u32,
    dirty: Vec<(usize, PixelRect)>,
}

impl GlyphAtlas {
    /// An empty atlas whose pages are `page_size` texels square (larger for a glyph that does not
    /// fit).
    pub fn new(page_size: u32) -> Self {
        Self {
            page_size,
            cache: HashMap::new(),
            rasterized: 0,
            pages: Vec::new(),
            shelf_x: 0,
            shelf_y: 0,
            shelf_h: 0,
            dirty: Vec::new(),
        }
    }

    /// The slot of glyph `id` of `font` at `px_size` physical pixels per em, rasterising and
    /// packing it on first use. `None` for a glyph without ink; that answer is cached too.
    pub fn glyph(&mut self, font: &MathFont, id: u16, px_size: f32) -> Option<AtlasSlot> {
        let key = GlyphKey::new(font, id, px_size);
        if !self.cache.contains_key(&key) {
            self.rasterized += 1;
            let slot = self.pack(font, id, px_size);
            self.cache.insert(key, slot);
        }
        self.cache.get(&key).copied().flatten()
    }

    /// How many glyphs were rasterised (cache misses, ink-less glyphs included).
    pub fn rasterized(&self) -> usize {
        self.rasterized
    }

    /// The pages, in slot order.
    pub fn pages(&self) -> &[AtlasPage] {
        &self.pages
    }

    /// The regions changed since the last call, as `(page, rect)`, for uploading; clears them.
    pub fn take_dirty(&mut self) -> Vec<(usize, PixelRect)> {
        std::mem::take(&mut self.dirty)
    }

    /// Rasterises and packs one glyph, returning its slot (`None` when it has no ink).
    fn pack(&mut self, font: &MathFont, id: u16, px_size: f32) -> Option<AtlasSlot> {
        let mask = rasterize(font, id, px_size)?;
        let bbox = mask.bbox;
        let (page, x, y) = self.place(bbox.width, bbox.height);
        {
            let dest = &mut self.pages[page];
            let stride = dest.size as usize;
            let w = bbox.width as usize;
            for (row, src) in mask.alpha.chunks_exact(w).enumerate() {
                let dst = (y as usize + row) * stride + x as usize;
                dest.alpha[dst..dst + w].copy_from_slice(src);
            }
        }
        let slot = AtlasSlot { page, x, y, bbox };
        self.dirty.push((
            page,
            PixelRect {
                x,
                y,
                w: bbox.width,
                h: bbox.height,
            },
        ));
        Some(slot)
    }

    /// Where a `w`×`h` mask goes: the current shelf of the last page, a fresh shelf below it, or
    /// a new page. Returns `(page, x, y)`.
    fn place(&mut self, w: u32, h: u32) -> (usize, u32, u32) {
        if !self.fits_last(w, h) {
            self.push_page(w, h);
        }
        let page = self.pages.len() - 1;
        let size = self.pages[page].size;
        if self.shelf_x.saturating_add(w) <= size && self.shelf_y.saturating_add(h) <= size {
            let at = (self.shelf_x, self.shelf_y);
            self.shelf_x = self.shelf_x.saturating_add(w.saturating_add(PAD));
            self.shelf_h = self.shelf_h.max(h);
            (page, at.0, at.1)
        } else {
            let y = self
                .shelf_y
                .saturating_add(self.shelf_h)
                .saturating_add(PAD);
            self.shelf_y = y;
            self.shelf_x = w.saturating_add(PAD);
            self.shelf_h = h;
            (page, 0, y)
        }
    }

    /// Whether a `w`×`h` mask fits the last page, in the current shelf or a fresh shelf below it.
    fn fits_last(&self, w: u32, h: u32) -> bool {
        let Some(last) = self.pages.last() else {
            return false;
        };
        let size = last.size;
        (self.shelf_x.saturating_add(w) <= size && self.shelf_y.saturating_add(h) <= size)
            || (w <= size
                && self
                    .shelf_y
                    .saturating_add(self.shelf_h)
                    .saturating_add(PAD)
                    .saturating_add(h)
                    <= size)
    }

    /// Starts a new page big enough for a `w`×`h` mask and resets the shelf to its top-left.
    fn push_page(&mut self, w: u32, h: u32) {
        let size = if w <= self.page_size && h <= self.page_size {
            self.page_size
        } else {
            self.page_size.max(w.max(h).saturating_add(PAD))
        };
        let n = size as usize;
        self.pages.push(AtlasPage {
            size,
            alpha: vec![0; n * n],
        });
        self.shelf_x = 0;
        self.shelf_y = 0;
        self.shelf_h = 0;
    }
}
