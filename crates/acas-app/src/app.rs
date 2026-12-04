//! The application state and its egui UI.

use acas_expr::build::*;
use acas_render::{DisplayList, LoadedFont, MathFont, RenderError, render};
use eframe::egui;

use crate::paint::{AtlasTextures, PaintColors, paint_list};

/// The em size of the demo formula, in points.
const DEMO_SIZE: f32 = 32.0;
/// The margin around the demo formula, in points.
const MARGIN: f32 = 10.0;

/// The AkinoCAS window. For now (P2.7) it shows one fixed formula.
pub struct AkinoApp {
    font: LoadedFont,
    glyphs: AtlasTextures,
    // Temporary until P2.8: one fixed demo formula, `(x² + 1) / y`.
    demo: DisplayList,
}

impl AkinoApp {
    /// A new app with the default math font. Fails only if a bundled font cannot be loaded.
    pub fn new() -> Result<Self, RenderError> {
        let font = LoadedFont::new(MathFont::default())?;
        // Temporary until P2.8: a fixed demo formula.
        let demo = render(
            &div(add(vec![pow(sym("x"), int(2)), int(1)]), sym("y")),
            None,
            &font,
            DEMO_SIZE,
        )?;
        Ok(Self {
            font,
            glyphs: AtlasTextures::default(),
            demo,
        })
    }

    /// Draws the whole window into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            let margin = egui::vec2(MARGIN, MARGIN);
            // The painter's box: the formula plus the margin on every side.
            let size =
                egui::vec2(self.demo.width, self.demo.ascent + self.demo.descent) + 2.0 * margin;
            let (_, painter) = ui.allocate_painter(size, egui::Sense::hover());
            // The formula's baseline-left corner: the box corner, inset by the margin and
            // dropped by the ascent.
            let origin =
                painter.clip_rect().left_top() + margin + egui::vec2(0.0, self.demo.ascent);
            paint_list(
                &painter,
                &mut self.glyphs,
                &self.demo,
                self.font.font(),
                origin,
                PaintColors::from_visuals(ui.visuals()),
            );
        });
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
