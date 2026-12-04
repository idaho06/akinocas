//! Painter B (ADR 0016 §3): draws an `acas-render` [`DisplayList`] with glyph masks from a
//! [`GlyphAtlas`], uploaded as egui textures (one per atlas page), on the physical pixel grid.

use acas_render::{DisplayItem, DisplayList, MathFont};
use eframe::egui;

use crate::atlas::{AtlasPage, AtlasSlot, GlyphAtlas, PixelRect};
use crate::snap::{mask_rect, snap_rect};

/// A glyph atlas plus one egui texture per atlas page, kept in step with it.
pub struct AtlasTextures {
    atlas: GlyphAtlas,
    textures: Vec<egui::TextureHandle>,
}

impl AtlasTextures {
    /// The default atlas page size in texels.
    pub const PAGE_SIZE: u32 = 1024;

    /// An empty atlas with pages of `page_size` texels and no textures yet.
    pub fn new(page_size: u32) -> Self {
        Self {
            atlas: GlyphAtlas::new(page_size),
            textures: Vec::new(),
        }
    }

    /// The atlas.
    pub fn atlas(&self) -> &GlyphAtlas {
        &self.atlas
    }

    /// How many page textures have been uploaded.
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }
}

impl Default for AtlasTextures {
    /// [`AtlasTextures::new`] with [`AtlasTextures::PAGE_SIZE`].
    fn default() -> Self {
        Self::new(Self::PAGE_SIZE)
    }
}

/// The colours of a painted formula.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaintColors {
    /// Glyphs and rules.
    pub ink: egui::Color32,
    /// The background behind the selected subexpression.
    pub highlight: egui::Color32,
}

impl PaintColors {
    /// Ink = the visuals' text colour, highlight = the selection background.
    pub fn from_visuals(visuals: &egui::Visuals) -> Self {
        Self {
            ink: visuals.text_color(),
            highlight: visuals.selection.bg_fill,
        }
    }
}

/// Paints `list` (laid out with `font` at an em size in points) with its baseline-left corner at
/// `origin` (points). Glyphs are rasterised at physical pixels (`pixels_per_point` of the
/// painter's context) and drawn 1:1 from the atlas.
pub fn paint_list(
    painter: &egui::Painter,
    glyphs: &mut AtlasTextures,
    list: &DisplayList,
    font: &MathFont,
    origin: egui::Pos2,
    colors: PaintColors,
) {
    let ppp = painter.ctx().pixels_per_point();
    // Phase 1: rasterise every glyph (on first use) and collect its slot; `None` = no ink.
    let slots = rasterize_glyphs(glyphs, list, font, ppp);
    // Phase 2: bring the textures in step with the atlas.
    sync_textures(painter, glyphs);
    // Phase 3: draw, in list order.
    let frame = Frame {
        painter,
        glyphs,
        origin,
        ppp,
        colors,
    };
    for (item, slot) in list.items.iter().zip(&slots) {
        match *item {
            DisplayItem::Background { x, y, w, h } => {
                paint_rect(&frame, x, y, w, h, frame.colors.highlight);
            }
            DisplayItem::Rule { x, y, w, h } => {
                paint_rect(&frame, x, y, w, h, frame.colors.ink);
            }
            DisplayItem::Glyph { x, y, .. } => {
                if let Some(slot) = slot {
                    paint_glyph(&frame, slot, x, y);
                }
            }
        }
    }
}

/// The slot of every glyph item of `list`, rasterised at `size * ppp` physical pixels per em.
fn rasterize_glyphs(
    glyphs: &mut AtlasTextures,
    list: &DisplayList,
    font: &MathFont,
    ppp: f32,
) -> Vec<Option<AtlasSlot>> {
    list.items
        .iter()
        .map(|item| match *item {
            DisplayItem::Glyph { id, size, .. } => glyphs.atlas.glyph(font, id, size * ppp),
            _ => None,
        })
        .collect()
}

/// Uploads every atlas page that has no texture yet (whole page) and patches the dirty regions
/// of the pages uploaded before.
fn sync_textures(painter: &egui::Painter, glyphs: &mut AtlasTextures) {
    let dirty = glyphs.atlas.take_dirty();
    let uploaded = glyphs.textures.len();
    while glyphs.textures.len() < glyphs.atlas.pages().len() {
        let page = glyphs.textures.len();
        let image = page_image(&glyphs.atlas.pages()[page]);
        let handle = painter.ctx().load_texture(
            format!("glyph-atlas-{page}"),
            image,
            egui::TextureOptions::NEAREST,
        );
        glyphs.textures.push(handle);
    }
    for &(page, rect) in &dirty {
        // Dirty regions of pages uploaded above are already in their full upload.
        if page < uploaded {
            let image = rect_image(&glyphs.atlas.pages()[page], rect);
            glyphs.textures[page].set_partial(
                [rect.x as usize, rect.y as usize],
                image,
                egui::TextureOptions::NEAREST,
            );
        }
    }
}

/// A whole atlas page as a white image whose alpha is the coverage.
fn page_image(page: &AtlasPage) -> egui::ColorImage {
    let size = page.size as usize;
    let rgba: Vec<u8> = page
        .alpha
        .iter()
        .flat_map(|&a| [255, 255, 255, a])
        .collect();
    egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba)
}

/// A dirty `rect` of an atlas `page` as a white image whose alpha is the coverage.
fn rect_image(page: &AtlasPage, rect: PixelRect) -> egui::ColorImage {
    let stride = page.size as usize;
    let w = rect.w as usize;
    let mut rgba = Vec::with_capacity(w * rect.h as usize * 4);
    for row in rect.y..rect.y + rect.h {
        let start = row as usize * stride + rect.x as usize;
        for &a in &page.alpha[start..start + w] {
            rgba.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w, rect.h as usize], &rgba)
}

/// What the draw helpers need: the painter, the (synced) atlas textures and the formula's
/// placement and colours.
struct Frame<'a> {
    painter: &'a egui::Painter,
    glyphs: &'a AtlasTextures,
    origin: egui::Pos2,
    ppp: f32,
    colors: PaintColors,
}

/// A rule or background at `(x, y)` relative to the formula's origin, snapped to physical
/// pixels and filled with `fill`.
fn paint_rect(frame: &Frame, x: f32, y: f32, w: f32, h: f32, fill: egui::Color32) {
    let [rx, ry, rw, rh] = snap_rect(frame.origin.x + x, frame.origin.y + y, w, h, frame.ppp);
    frame.painter.rect_filled(
        egui::Rect::from_min_size(egui::pos2(rx, ry), egui::vec2(rw, rh)),
        0.0,
        fill,
    );
}

/// The glyph with `slot` at baseline origin `(x, y)` relative to the formula's origin: one
/// textured mesh, 1:1 from its atlas page, tinted with the ink colour.
fn paint_glyph(frame: &Frame, slot: &AtlasSlot, x: f32, y: f32) {
    let page = &frame.glyphs.atlas.pages()[slot.page];
    let size = page.size as f32;
    let [rx, ry, rw, rh] = mask_rect(
        frame.origin.x + x,
        frame.origin.y + y,
        &slot.bbox,
        frame.ppp,
    );
    let uv = egui::Rect::from_min_max(
        egui::pos2(slot.x as f32 / size, slot.y as f32 / size),
        egui::pos2(
            (slot.x + slot.bbox.width) as f32 / size,
            (slot.y + slot.bbox.height) as f32 / size,
        ),
    );
    frame.painter.image(
        frame.glyphs.textures[slot.page].id(),
        egui::Rect::from_min_size(egui::pos2(rx, ry), egui::vec2(rw, rh)),
        uv,
        frame.colors.ink,
    );
}
