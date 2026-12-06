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
    for (item, slot) in list.items.iter().zip(slots) {
        match *item {
            DisplayItem::Background { x, y, w, h } => {
                paint_rect(&frame, x, y, w, h, frame.colors.highlight);
            }
            DisplayItem::Rule { x, y, w, h } => {
                paint_rect(&frame, x, y, w, h, frame.colors.ink);
            }
            DisplayItem::Glyph { x, y, .. } => {
                if let Some(slot) = slot {
                    paint_glyph(&frame, &slot, x, y);
                }
            }
        }
    }
}

/// One slot per item of `list` (`None` for non-glyph items and ink-less glyphs), rasterised at
/// `size * ppp` physical pixels per em.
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

/// A formula's effective box in its own coordinates (y down, the baseline at y = 0): how far
/// its ink really reaches left of the origin is not needed (the rows start at the label), so
/// only the width, the height above the baseline and the depth below it.
#[derive(Clone, Copy)]
pub(crate) struct FormulaBox {
    /// Advance width, widened to the ink.
    pub(crate) width: f32,
    /// Height above the baseline (positive).
    pub(crate) ascent: f32,
    /// Depth below the baseline (positive).
    pub(crate) descent: f32,
}

/// The laid-out formula's effective box (Phase 6 follow-up, the owner's P6.9 live check):
/// its reported `width`/`ascent`/`descent` widened to the actual ink of its glyphs — the
/// union of the glyph atlas slots' mask boxes at `ppp` physical pixels per point, which is
/// exactly what is drawn, plus half a physical pixel for the origin's snapping to the pixel
/// grid — so a row sized from the box contains every glyph mesh of the formula, however
/// deep a stacked fraction goes. The slots come from the atlas cache (via
/// [`rasterize_glyphs`]), so a repaint that changes nothing rasterises nothing (P6.9).
pub(crate) fn formula_box(
    glyphs: &mut AtlasTextures,
    font: &MathFont,
    list: &DisplayList,
    ppp: f32,
) -> FormulaBox {
    let mut fm = FormulaBox {
        width: list.width,
        ascent: list.ascent,
        descent: list.descent,
    };
    let half = 0.5 / ppp;
    for (item, slot) in list
        .items
        .iter()
        .zip(rasterize_glyphs(glyphs, list, font, ppp))
    {
        let DisplayItem::Glyph { x, y, .. } = *item else {
            continue;
        };
        let Some(slot) = slot else {
            continue;
        };
        let bbox = &slot.bbox;
        let right = (bbox.left + bbox.width as i32) as f32;
        let bottom = (bbox.top + bbox.height as i32) as f32;
        fm.ascent = fm.ascent.max(-(y + (bbox.top as f32 - half) / ppp));
        fm.descent = fm.descent.max(y + bottom / ppp + half);
        fm.width = fm.width.max(x + right / ppp + half);
    }
    fm
}

/// Uploads every atlas page that has no texture yet (whole page) and patches each dirty page
/// once — one `set_partial` per page per frame (P6.9; [`GlyphAtlas::take_dirty`] reports at most
/// one rect per page).
fn sync_textures(painter: &egui::Painter, glyphs: &mut AtlasTextures) {
    let dirty = glyphs.atlas.take_dirty();
    let uploaded = glyphs.textures.len();
    for page in uploaded..glyphs.atlas.pages().len() {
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

/// A whole atlas page as a white image whose alpha is the coverage: the page-sized rect.
fn page_image(page: &AtlasPage) -> egui::ColorImage {
    let size = page.size;
    let full = PixelRect {
        x: 0,
        y: 0,
        w: size,
        h: size,
    };
    rect_image(page, full)
}

/// A `rect` of an atlas `page` as a white image whose alpha is the coverage.
fn rect_image(page: &AtlasPage, rect: PixelRect) -> egui::ColorImage {
    let stride = page.size as usize;
    let x = rect.x as usize;
    let w = rect.w as usize;
    let mut rgba = Vec::with_capacity(w * rect.h as usize * 4);
    for row in rect.y..rect.y + rect.h {
        let start = row as usize * stride + x;
        rgba.extend(
            page.alpha[start..start + w]
                .iter()
                .flat_map(|&a| [255, 255, 255, a]),
        );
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

/// The screen rect of `list`'s selection background when painted with its baseline-left corner
/// at `origin`; `None` when the list has no background (no selection was laid out).
pub(crate) fn selection_rect(list: &DisplayList, origin: egui::Pos2) -> Option<egui::Rect> {
    let mut rect: Option<egui::Rect> = None;
    for item in &list.items {
        if let DisplayItem::Background { x, y, w, h } = *item {
            let background = egui::Rect::from_min_size(origin + egui::vec2(x, y), egui::vec2(w, h));
            rect = Some(match rect {
                Some(rect) => rect.union(background),
                None => background,
            });
        }
    }
    rect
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
