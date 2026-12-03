//! Spike S3.6: the comparison window (`just spike s3-render`).
//!
//! Every corpus formula is shown three ways so a human can judge quality on screen: formulary
//! laid out and painted with painter B, latex-rust laid out and painted with painter B, and
//! latex-rust's own PNG rasterizer. The left panel lists the corpus, the status bar lists the
//! keys; `G` switches to a gallery of formulary/latex pairs over the whole corpus.

use std::collections::HashMap;
use std::time::Instant;

use eframe::egui;

use crate::FONTS;
use crate::corpus::{CORPUS, Formula, doc, selectable_count, with_highlight};
use crate::latex::latex_list;
use crate::layout::{DisplayList, formulary_list};
use crate::paint::{GlyphTextures, paint_list};

/// Em sizes in egui points that `+`/`-` step through.
const SIZES: [f32; 5] = [14.0, 18.0, 24.0, 32.0, 48.0];

/// Index of the starting size (24 pt) in [`SIZES`].
const START_SIZE: usize = 2;

/// Cache key of a rendered PNG: formula, font, size in quarter points, ppp in hundredths, theme
/// (the ink colour is baked into the PNG).
type PngKey = (usize, usize, u32, u32, bool);

/// The comparison window.
pub struct App {
    fm_fonts: Vec<formulary::MathFont<'static>>,
    lx_fonts: Vec<latex_rust::MathFont>,
    formula: usize,
    font: usize,
    size_ix: usize,
    highlight: Option<usize>,
    dark: bool,
    gallery: bool,
    textures: GlyphTextures,
    png_cache: HashMap<PngKey, Option<egui::TextureHandle>>,
    /// The failure message behind each cached `None` in `png_cache`.
    png_errors: HashMap<PngKey, String>,
}

impl App {
    /// Loads the three embedded fonts for both libraries. A failure here is a programming error
    /// (the fonts are compiled in), so it panics.
    pub fn new() -> Self {
        let fm_fonts: Vec<_> = FONTS
            .into_iter()
            .map(|(name, bytes)| formulary::MathFont::new(bytes, 0).expect(name))
            .collect();
        let lx_fonts: Vec<_> = FONTS
            .into_iter()
            .map(|(name, bytes)| latex_rust::MathFont::from_bytes(bytes).expect(name))
            .collect();
        Self {
            fm_fonts,
            lx_fonts,
            formula: 0,
            font: 0,
            size_ix: START_SIZE,
            highlight: None,
            dark: false,
            gallery: false,
            textures: GlyphTextures::new(),
            png_cache: HashMap::new(),
            png_errors: HashMap::new(),
        }
    }

    /// The current em size in egui points.
    fn size(&self) -> f32 {
        SIZES[self.size_ix]
    }

    // ---- keys ---------------------------------------------------------------------------------

    fn handle_keys(&mut self, ctx: &egui::Context) {
        // Consume Tab so egui's focus navigation does not also move through the formula list.
        let (tab, shift_tab) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Tab),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab),
            )
        });
        if tab || shift_tab {
            self.step_highlight(shift_tab);
        }
        ctx.input(|i| {
            if i.key_pressed(egui::Key::ArrowDown) {
                self.formula = (self.formula + 1) % CORPUS.len();
                self.highlight = None;
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                self.formula = (self.formula + CORPUS.len() - 1) % CORPUS.len();
                self.highlight = None;
            }
            if i.key_pressed(egui::Key::Escape) {
                self.highlight = None;
            }
            if i.key_pressed(egui::Key::F) {
                self.font = (self.font + 1) % FONTS.len();
            }
            if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                self.size_ix = (self.size_ix + 1).min(SIZES.len() - 1);
            }
            if i.key_pressed(egui::Key::Minus) {
                self.size_ix = self.size_ix.saturating_sub(1);
            }
            if i.key_pressed(egui::Key::D) {
                self.dark = !self.dark;
            }
            if i.key_pressed(egui::Key::G) {
                self.gallery = !self.gallery;
            }
        });
    }

    /// Tab (forward) / Shift+Tab (backward) through the selectable elements of the current
    /// formula: None → 0 → … → n-1 → None.
    fn step_highlight(&mut self, backward: bool) {
        let n = selectable_count(CORPUS[self.formula].mathml);
        if n == 0 {
            self.highlight = None;
            return;
        }
        self.highlight = match (backward, self.highlight) {
            (false, None) => Some(0),
            (false, Some(k)) if k + 1 >= n => None,
            (false, Some(k)) => Some(k + 1),
            (true, None) => Some(n - 1),
            (true, Some(0)) => None,
            (true, Some(k)) => Some(k - 1),
        };
    }

    // ---- panels -------------------------------------------------------------------------------

    fn formula_list(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, f) in CORPUS.iter().enumerate() {
                    if ui.selectable_label(i == self.formula, f.name).clicked() {
                        self.formula = i;
                        self.highlight = None;
                    }
                }
            });
    }

    fn status_line(&self, ui: &mut egui::Ui) {
        let f = &CORPUS[self.formula];
        let n = selectable_count(f.mathml);
        let highlight = match self.highlight {
            Some(k) if k < n => {
                let shown = k + 1;
                format!("{shown}/{n}")
            }
            _ => "none".to_string(),
        };
        let font_name = FONTS[self.font].0;
        let size = self.size();
        let px = size * ui.ctx().pixels_per_point();
        let ppp = ui.ctx().pixels_per_point();
        let textures = self.textures.texture_count();
        ui.label(format!(
            "font: {font_name} | size: {size} pt = {px:.1} px | ppp: {ppp:.2} | highlight: {highlight} | glyph textures: {textures} | keys: ↑↓ formula, Tab/Shift+Tab highlight, F font, +/- size, D dark, G gallery"
        ));
    }

    // ---- central panel, one formula -----------------------------------------------------------

    fn detail(&mut self, ui: &mut egui::Ui) {
        let f = CORPUS[self.formula];
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.heading(f.name);
                match f.latex() {
                    Ok(latex) => {
                        ui.label(egui::RichText::new(latex).monospace().small());
                    }
                    Err(e) => {
                        ui.colored_label(egui::Color32::RED, format!("latex error: {e}"));
                    }
                }
                self.row_formulary(ui, &f);
                ui.separator();
                self.row_latex(ui, &f);
                ui.separator();
                self.row_png(ui, &f);
            });
    }

    /// Row 1: formulary layout of the MathML (with the highlight baked in) + painter B.
    fn row_formulary(&mut self, ui: &mut egui::Ui, f: &Formula) {
        ui.label("formulary + painter B");
        let body = self
            .highlight
            .and_then(|k| with_highlight(f.mathml, k))
            .unwrap_or_else(|| f.mathml.to_string());
        let start = Instant::now();
        let result = formulary_list(&self.fm_fonts[self.font], &doc(&body), self.size());
        let layout_us = elapsed_us(&start);
        match result {
            Ok(list) => {
                self.draw_list(ui, &list);
                layout_line(ui, layout_us);
            }
            Err(e) => error_line(ui, &e),
        }
    }

    /// Row 2: latex-rust layout of the formula's LaTeX + painter B (no highlight).
    fn row_latex(&mut self, ui: &mut egui::Ui, f: &Formula) {
        ui.label("latex-rust layout + painter B");
        let start = Instant::now();
        let result = f
            .latex()
            .and_then(|latex| latex_list(&self.lx_fonts[self.font], &latex, self.size()));
        let layout_us = elapsed_us(&start);
        match result {
            Ok(list) => {
                self.draw_list(ui, &list);
                layout_line(ui, layout_us);
            }
            Err(e) => error_line(ui, &e),
        }
    }

    /// Row 3: latex-rust's own PNG rasterizer, decoded and drawn 1:1 (cached per key).
    fn row_png(&mut self, ui: &mut egui::Ui, f: &Formula) {
        ui.label("latex-rust PNG (its own rasterizer)");
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let size = self.size();
        let ink = ui.visuals().text_color();
        let key = (
            self.formula,
            self.font,
            (size * 4.0).round() as u32,
            (ppp * 100.0).round() as u32,
            self.dark,
        );
        let start = Instant::now();
        let outcome = self.png_outcome(&ctx, f, key, size, ppp, ink);
        let layout_us = elapsed_us(&start);
        match outcome {
            Ok(Some(texture)) => {
                let [w, h] = texture.resolution();
                ui.image((texture.id(), egui::vec2(w as f32 / ppp, h as f32 / ppp)));
                layout_line(ui, layout_us);
            }
            Ok(None) => {
                let e = self
                    .png_errors
                    .get(&key)
                    .map_or("render failed", String::as_str);
                ui.colored_label(egui::Color32::RED, format!("n/a: {e}"));
            }
            Err(e) => {
                ui.colored_label(egui::Color32::RED, format!("n/a: {e}"));
            }
        }
    }

    /// The cached PNG texture of `f` for `key`, rendering and caching it on first use. `Err` is a
    /// LaTeX failure (not cached); a render or decode failure is cached as `None` plus its
    /// message in `png_errors`.
    fn png_outcome(
        &mut self,
        ctx: &egui::Context,
        f: &Formula,
        key: PngKey,
        size: f32,
        ppp: f32,
        ink: egui::Color32,
    ) -> Result<Option<egui::TextureHandle>, String> {
        let latex = f.latex()?;
        if !self.png_cache.contains_key(&key) {
            let rendered = self.render_png(ctx, &latex, key, size, ppp, ink);
            if let Err(e) = &rendered {
                self.png_errors.insert(key, e.clone());
            }
            self.png_cache.insert(key, rendered.ok());
        }
        Ok(self.png_cache.get(&key).cloned().flatten())
    }

    /// Renders `latex` with latex-rust's PNG rasterizer and uploads the decoded image as a
    /// texture (premultiplied RGBA, as `Pixmap::decode_png` returns it).
    fn render_png(
        &self,
        ctx: &egui::Context,
        latex: &str,
        key: PngKey,
        size: f32,
        ppp: f32,
        ink: egui::Color32,
    ) -> Result<egui::TextureHandle, String> {
        let options = latex_rust::PngOptions {
            font_size_pt: dim(size),
            dpi: dim(72.0 * ppp),
            color: latex_rust::Color::rgb(ink.r(), ink.g(), ink.b()),
            background: latex_rust::PngBackground::Transparent,
            display: true,
        };
        let bytes = latex_rust::latex_to_png(latex, &self.lx_fonts[self.font], &options)
            .map_err(|e| e.to_string())?;
        let pixmap = tiny_skia::Pixmap::decode_png(&bytes).map_err(|e| e.to_string())?;
        let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
        if w == 0 || h == 0 {
            return Err("empty PNG".to_string());
        }
        let image = egui::ColorImage::from_rgba_premultiplied([w, h], pixmap.data());
        let name = format!("png-{}-{}-{}-{}-{}", key.0, key.1, key.2, key.3, key.4);
        Ok(ctx.load_texture(name, image, egui::TextureOptions::NEAREST))
    }

    // ---- central panel, gallery -----------------------------------------------------------------

    fn gallery(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for f in CORPUS {
                    ui.label(egui::RichText::new(f.name).small());
                    ui.horizontal(|ui| {
                        self.gallery_cell(ui, f, false);
                        self.gallery_cell(ui, f, true);
                    });
                    ui.separator();
                }
            });
    }

    /// One gallery column: formulary (left) or latex-rust layout (right), both + painter B.
    fn gallery_cell(&mut self, ui: &mut egui::Ui, f: &Formula, latex_side: bool) {
        ui.vertical(|ui| {
            let caption = if latex_side {
                "latex-rust layout"
            } else {
                "formulary"
            };
            ui.label(egui::RichText::new(caption).small());
            let size = self.size();
            let result = if latex_side {
                f.latex()
                    .and_then(|latex| latex_list(&self.lx_fonts[self.font], &latex, size))
            } else {
                formulary_list(&self.fm_fonts[self.font], &f.mathml_doc(), size)
            };
            match result {
                Ok(list) => self.draw_list(ui, &list),
                Err(e) => error_line(ui, &e),
            }
        });
    }

    // ---- drawing --------------------------------------------------------------------------------

    /// Allocates room for `list` and paints it with painter B, its baseline-left corner at the
    /// allocated rect's 8-point padding.
    fn draw_list(&mut self, ui: &mut egui::Ui, list: &DisplayList) {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(list.width + 16.0, list.ascent + list.descent + 16.0),
            egui::Sense::hover(),
        );
        let origin = egui::pos2(rect.min.x + 8.0, rect.min.y + 8.0 + list.ascent);
        paint_list(
            ui.painter(),
            &mut self.textures,
            list,
            self.font,
            origin,
            ui.ctx().pixels_per_point(),
            ui.visuals().text_color(),
            highlight_color(self.dark),
        );
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_keys(ui.ctx());
        ui.ctx().set_visuals(if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        egui::Panel::left("formulas")
            .default_size(240.0)
            .show(ui, |ui| self.formula_list(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_line(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            if self.gallery {
                self.gallery(ui);
            } else {
                self.detail(ui);
            }
        });
    }
}

/// Duration since `start` in µs.
fn elapsed_us(start: &Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e6
}

/// The small per-row layout timing line.
fn layout_line(ui: &mut egui::Ui, us: f64) {
    ui.label(egui::RichText::new(format!("layout: {us:.1} µs")).small());
}

/// A red error line.
fn error_line(ui: &mut egui::Ui, e: &str) {
    ui.colored_label(egui::Color32::RED, format!("error: {e}"));
}

/// The highlight fill of rendering.md §3, per theme.
fn highlight_color(dark: bool) -> egui::Color32 {
    if dark {
        egui::Color32::from_rgba_unmultiplied(0x3a, 0x5f, 0x9f, 0x99)
    } else {
        egui::Color32::from_rgba_unmultiplied(0x3a, 0x5f, 0x9f, 0x55)
    }
}

/// `f` as a latex-rust `Dim` (an IEEE-754 binary32 holding ems).
fn dim(f: f32) -> latex_rust::Dim {
    latex_rust::Dim::from_ieee32_bits(f.to_bits())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_loads_every_font_for_both_libraries() {
        let app = App::new();
        assert_eq!(app.fm_fonts.len(), 3);
        assert_eq!(app.lx_fonts.len(), 3);
    }
}
