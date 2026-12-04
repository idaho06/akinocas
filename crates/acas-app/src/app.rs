//! The application state and its egui UI.

use acas_render::RenderError;
use eframe::egui;

use crate::paint::AtlasTextures;

/// The AkinoCAS window. For now (P2.7) it shows one fixed formula.
pub struct AkinoApp {
    glyphs: AtlasTextures,
}

impl AkinoApp {
    /// A new app with the default math font. Fails only if a bundled font cannot be loaded.
    pub fn new() -> Result<Self, RenderError> {
        todo!("P2.7b")
    }

    /// Draws the whole window into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let _ = ui;
        todo!("P2.7b")
    }

    /// The glyph atlas and its textures.
    pub fn glyphs(&self) -> &AtlasTextures {
        &self.glyphs
    }
}

impl eframe::App for AkinoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
