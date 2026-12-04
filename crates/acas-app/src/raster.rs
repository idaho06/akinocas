//! Glyph outlines (skrifa) rasterised to 8-bit coverage masks (tiny-skia) at a physical pixel
//! size (ADR 0016 §3).

use acas_render::MathFont;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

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
    let font_ref = FontRef::new(font.bytes).ok()?;
    let glyph = font_ref.outline_glyphs().get(GlyphId::new(u32::from(id)))?;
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
    // Both spans are positive (checked above); the saturating cast only clamps absurd sizes,
    // which `Pixmap::new` rejects anyway.
    let width = (max_x.ceil() - min_x.floor()) as u32;
    let height = (max_y.ceil() - min_y.floor()) as u32;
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
        bbox: GlyphBox {
            width,
            height,
            left,
            top,
        },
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
