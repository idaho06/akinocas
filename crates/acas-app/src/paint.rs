//! Painter B (ADR 0016 §3): draws an `acas-render` [`DisplayList`] with glyph masks from a
//! [`GlyphAtlas`], uploaded as egui textures (one per atlas page), on the physical pixel grid.

use acas_render::{DisplayList, MathFont};
use eframe::egui;

use crate::atlas::GlyphAtlas;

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
        let _ = page_size;
        todo!("P2.7b")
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
        let _ = visuals;
        todo!("P2.7b")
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
    let _ = (painter, glyphs, list, font, origin, colors);
    todo!("P2.7b")
}
