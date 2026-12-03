//! Painter B, part 1: glyph outlines (skrifa) rasterized to coverage masks (tiny-skia), cached.
//!
//! Masks are made at **physical** pixel sizes (`size in points × pixels_per_point`), so they can be
//! drawn 1:1 on a pixel-snapped origin.

use std::collections::HashMap;

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::FONTS;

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

/// The cache key's size component: `px_size` in quarter physical pixels.
pub(crate) fn quarter_px(px_size: f32) -> u32 {
    (px_size * 4.0).round() as u32
}

/// Rasterizes glyphs of the three committed fonts and caches the masks by
/// `(font index, glyph id, pixel size in quarter pixels)`.
#[derive(Default)]
pub struct Rasterizer {
    cache: HashMap<(usize, u16, u32), Option<GlyphMask>>,
    misses: usize,
}

impl Rasterizer {
    /// A rasterizer for the three committed fonts.
    pub fn new() -> Self {
        Self::default()
    }

    /// The mask of glyph `id` of font `font` (index into [`crate::FONTS`]) at `px_size`
    /// physical pixels per em. `None` for a glyph without ink (e.g. a space), an unknown glyph id
    /// or font index. Results, `None` included, are cached.
    pub fn glyph(&mut self, font: usize, id: u16, px_size: f32) -> Option<&GlyphMask> {
        let bytes = FONTS.get(font).map(|(_, bytes)| *bytes)?;
        let key = (font, id, quarter_px(px_size));
        if !self.cache.contains_key(&key) {
            self.misses += 1;
            let mask = rasterize(bytes, id, px_size);
            self.cache.insert(key, mask);
        }
        self.cache.get(&key).and_then(Option::as_ref)
    }

    /// How many glyphs were actually rasterized (cache misses) so far.
    pub fn misses(&self) -> usize {
        self.misses
    }
}

/// Rasterizes glyph `id` of `font_bytes` at `px_size` physical pixels per em, or `None` when the
/// glyph has no ink.
fn rasterize(font_bytes: &[u8], id: u16, px_size: f32) -> Option<GlyphMask> {
    let font = FontRef::new(font_bytes).ok()?;
    let glyph = font.outline_glyphs().get(GlyphId::new(u32::from(id)))?;
    let mut pen = PathPen::new();
    glyph
        .draw(
            DrawSettings::unhinted(Size::new(px_size), LocationRef::default()),
            &mut pen,
        )
        .ok()?;
    let (min_x, min_y, max_x, max_y) = pen.bounds()?;
    if max_x <= min_x || max_y <= min_y {
        return None; // zero-area bounds: no ink
    }
    let path = pen.finish()?;
    let left = min_x.floor() as i32;
    let top = min_y.floor() as i32;
    let right = max_x.ceil() as i32;
    let bottom = max_y.ceil() as i32;
    let width = (right - left).max(1) as u32;
    let height = (bottom - top).max(1) as u32;
    let mut pixmap = Pixmap::new(width, height)?;
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    pixmap.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::from_translate(-(left as f32), -(top as f32)),
        None,
    );
    // The pixmap is RGBA premultiplied; a white fill makes the alpha channel the coverage.
    let alpha = pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| px[3])
        .collect();
    Some(GlyphMask {
        width,
        height,
        left,
        top,
        alpha,
    })
}

/// An [`OutlinePen`] that builds a y-down pixel path and tracks the bounds of all its points.
struct PathPen {
    builder: PathBuilder,
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    points: usize,
}

impl PathPen {
    fn new() -> Self {
        Self {
            builder: PathBuilder::new(),
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
            points: 0,
        }
    }

    /// Records a font-convention (y up) point, flipping it to y down.
    fn point(&mut self, x: f32, y_up: f32) -> f32 {
        let y = -y_up;
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x);
        self.max_y = self.max_y.max(y);
        self.points += 1;
        y
    }

    /// The bounds of all points in y-down pixels, or `None` if there were none.
    fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        if self.points == 0 {
            None
        } else {
            Some((self.min_x, self.min_y, self.max_x, self.max_y))
        }
    }

    fn finish(self) -> Option<tiny_skia::Path> {
        self.builder.finish()
    }
}

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        let y = self.point(x, y);
        self.builder.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let y = self.point(x, y);
        self.builder.line_to(x, y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let cy0 = self.point(cx0, cy0);
        let y = self.point(x, y);
        self.builder.quad_to(cx0, cy0, x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let cy0 = self.point(cx0, cy0);
        let cy1 = self.point(cx1, cy1);
        let y = self.point(x, y);
        self.builder.cubic_to(cx0, cy0, cx1, cy1, x, y);
    }

    fn close(&mut self) {
        self.builder.close();
    }
}
