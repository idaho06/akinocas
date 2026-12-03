//! Painter B, part 2: placing glyph masks and rules on the physical pixel grid.
//!
//! All inputs and outputs are in egui points; `ppp` is egui's `pixels_per_point`. Rects are
//! `[min_x, min_y, width, height]`.

use std::collections::HashMap;

use eframe::egui;

use crate::layout::{DisplayList, Item};
use crate::raster::{GlyphMask, Rasterizer, quarter_px};

/// Where to draw `mask` for a glyph whose origin is at `(x, y)`: the origin is snapped to the
/// nearest physical pixel, then the mask is placed 1:1 (one texel per physical pixel).
pub fn mask_rect(x: f32, y: f32, mask: &GlyphMask, ppp: f32) -> [f32; 4] {
    let ox = (x * ppp).round();
    let oy = (y * ppp).round();
    [
        (ox + mask.left as f32) / ppp,
        (oy + mask.top as f32) / ppp,
        mask.width as f32 / ppp,
        mask.height as f32 / ppp,
    ]
}

/// A rule (fraction bar, overbar) or background snapped to the physical pixel grid: each edge
/// rounded to the nearest physical pixel, but never thinner or narrower than one physical pixel.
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

/// Uploaded glyph masks, cached by the same `(font, glyph id, quarter pixels)` key as the
/// [`Rasterizer`].
#[derive(Default)]
pub struct GlyphTextures {
    raster: Rasterizer,
    textures: HashMap<(usize, u16, u32), Option<egui::TextureHandle>>,
}

impl GlyphTextures {
    /// An empty cache over a fresh [`Rasterizer`].
    pub fn new() -> Self {
        Self::default()
    }

    /// How many glyph textures have been uploaded so far.
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }
}

/// Paints `list` (laid out at em size in POINTS) with its baseline-left corner at `origin` (points).
#[allow(clippy::too_many_arguments)]
pub fn paint_list(
    painter: &egui::Painter,
    textures: &mut GlyphTextures,
    list: &DisplayList,
    font: usize,
    origin: egui::Pos2,
    ppp: f32,
    ink: egui::Color32,
    highlight: egui::Color32,
) {
    for item in &list.items {
        match *item {
            Item::Background { x, y, w, h } => {
                painter.rect_filled(snapped(origin, x, y, w, h, ppp), 0.0, highlight);
            }
            Item::Rule { x, y, w, h } => {
                painter.rect_filled(snapped(origin, x, y, w, h, ppp), 0.0, ink);
            }
            Item::Glyph { id, x, y, size } => paint_glyph(
                painter,
                textures,
                GlyphDraw {
                    font,
                    id,
                    x: origin.x + x,
                    y: origin.y + y,
                    px: size * ppp,
                    ppp,
                    ink,
                },
            ),
        }
    }
}

/// One glyph of a display list, resolved against the paint origin.
struct GlyphDraw {
    font: usize,
    id: u16,
    /// Glyph origin (baseline point) in points.
    x: f32,
    y: f32,
    /// Em size in physical pixels.
    px: f32,
    ppp: f32,
    ink: egui::Color32,
}

/// The `snap_rect` of an item at `(x, y)` relative to `origin`, as an egui rect.
fn snapped(origin: egui::Pos2, x: f32, y: f32, w: f32, h: f32, ppp: f32) -> egui::Rect {
    let [rx, ry, rw, rh] = snap_rect(origin.x + x, origin.y + y, w, h, ppp);
    egui::Rect::from_min_size(egui::pos2(rx, ry), egui::vec2(rw, rh))
}

/// Rasterizes (if needed), uploads (if needed) and draws one glyph.
fn paint_glyph(painter: &egui::Painter, textures: &mut GlyphTextures, g: GlyphDraw) {
    let Some(mask) = textures.raster.glyph(g.font, g.id, g.px) else {
        return;
    };
    let key = (g.font, g.id, quarter_px(g.px));
    let handle = textures
        .textures
        .entry(key)
        .or_insert_with(|| Some(upload_glyph(painter, mask, g.font, g.id, key.2)));
    let Some(handle) = handle else {
        return;
    };
    let [rx, ry, rw, rh] = mask_rect(g.x, g.y, mask, g.ppp);
    painter.image(
        handle.id(),
        egui::Rect::from_min_size(egui::pos2(rx, ry), egui::vec2(rw, rh)),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        g.ink,
    );
}

/// Uploads `mask` as a white texture whose alpha is the coverage, tinted by `paint_list`'s caller.
fn upload_glyph(
    painter: &egui::Painter,
    mask: &GlyphMask,
    font: usize,
    id: u16,
    quarter: u32,
) -> egui::TextureHandle {
    let rgba: Vec<u8> = mask
        .alpha
        .iter()
        .flat_map(|&a| [255, 255, 255, a])
        .collect();
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [mask.width as usize, mask.height as usize],
        &rgba,
    );
    painter.ctx().load_texture(
        format!("glyph-{font}-{id}-{quarter}"),
        image,
        egui::TextureOptions::NEAREST,
    )
}
