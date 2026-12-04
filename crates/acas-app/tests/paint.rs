//! Painter B in egui (P2.7b; ADR 0016 §3): display lists drawn from the glyph atlas, the app's UI
//! fonts and the app shell, headless with `egui_kittest`.

use acas_app::app::AkinoApp;
use acas_app::fonts::install_fonts;
use acas_app::paint::{AtlasTextures, PaintColors, paint_list};
use acas_app::raster::rasterize;
use acas_expr::build::*;
use acas_expr::{Expr, Path};
use acas_render::{DisplayItem, DisplayList, LoadedFont, MathFont, render};
use eframe::egui::{self, Shape, TextureId};
use egui_kittest::Harness;

const SIZE: f32 = 24.0;

/// A display list and the atlas it is painted from.
struct Canvas {
    glyphs: AtlasTextures,
    list: DisplayList,
    font: MathFont,
}

impl Canvas {
    fn new(expr: &Expr, selection: Option<&Path>, page_size: u32) -> Self {
        let font = MathFont::default();
        let loaded = LoadedFont::new(font).expect("font");
        Self {
            glyphs: AtlasTextures::new(page_size),
            list: render(expr, selection, &loaded, SIZE).expect("lays out"),
            font,
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        let (_, painter) = ui.allocate_painter(egui::vec2(600.0, 200.0), egui::Sense::hover());
        let origin = painter.clip_rect().left_top() + egui::vec2(10.0, 100.0);
        let colors = PaintColors::from_visuals(ui.visuals());
        paint_list(
            &painter,
            &mut self.glyphs,
            &self.list,
            &self.font,
            origin,
            colors,
        );
    }
}

/// `(x² + 1) / y` with the numerator selected: glyphs, a fraction rule and a background.
fn formula() -> Expr {
    div(add(vec![pow(sym("x"), int(2)), int(1)]), sym("y"))
}

fn harness(canvas: Canvas, ppp: f32) -> Harness<'static, Canvas> {
    Harness::builder()
        .with_size([640.0, 240.0])
        .with_pixels_per_point(ppp)
        .with_context_setup(install_fonts)
        .build_ui_state(|ui, c: &mut Canvas| c.show(ui), canvas)
}

fn painted(ppp: f32) -> Harness<'static, Canvas> {
    let mut h = harness(Canvas::new(&formula(), Some(&Path(vec![0])), 1024), ppp);
    h.run();
    h
}

/// Every shape of the last frame, nested `Shape::Vec`s flattened.
fn shapes(h: &Harness<'_, Canvas>) -> Vec<Shape> {
    fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(inner) => inner.iter().for_each(|s| flatten(s, out)),
            other => out.push(other.clone()),
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        flatten(&clipped.shape, &mut out);
    }
    out
}

/// Meshes drawn with one of our textures (egui's own font texture is `Managed(0)`).
fn glyph_meshes(h: &Harness<'_, Canvas>) -> usize {
    shapes(h)
        .iter()
        .filter(|s| matches!(s, Shape::Mesh(m) if m.texture_id != TextureId::Managed(0)))
        .count()
}

fn inked_glyphs(list: &DisplayList, ppp: f32) -> usize {
    list.items
        .iter()
        .filter(|item| match **item {
            DisplayItem::Glyph { id, size, .. } => {
                rasterize(&MathFont::default(), id, size * ppp).is_some()
            }
            _ => false,
        })
        .count()
}

fn total_coverage(glyphs: &AtlasTextures) -> u64 {
    glyphs
        .atlas()
        .pages()
        .iter()
        .flat_map(|p| p.alpha.iter())
        .map(|&a| u64::from(a))
        .sum()
}

#[test]
fn a_formula_paints_and_uploads_its_page() {
    let h = painted(1.0);
    let glyphs = &h.state().glyphs;
    assert!(glyphs.atlas().rasterized() > 0);
    assert_eq!(glyphs.atlas().pages().len(), 1);
    assert_eq!(glyphs.texture_count(), 1, "one texture per atlas page");
}

#[test]
fn every_inked_glyph_is_drawn_as_one_textured_mesh() {
    for ppp in [1.0, 2.0] {
        let h = painted(ppp);
        let expected = inked_glyphs(&h.state().list, ppp);
        assert!(expected >= 4, "x, 2, +, 1, y …: {expected}");
        assert_eq!(glyph_meshes(&h), expected, "at ppp {ppp}");
    }
}

#[test]
fn painting_again_adds_nothing_to_the_atlas() {
    let mut h = painted(1.0);
    let rasterized = h.state().glyphs.atlas().rasterized();
    let textures = h.state().glyphs.texture_count();
    h.run_steps(5);
    assert_eq!(h.state().glyphs.atlas().rasterized(), rasterized);
    assert_eq!(h.state().glyphs.texture_count(), textures);
}

#[test]
fn every_page_gets_a_texture_when_pages_are_small() {
    let big = matrix(vec![
        vec![formula(), sym("alpha"), sym("beta")],
        vec![sym("gamma"), func("sqrt", vec![sym("z")]), sym("delta")],
    ]);
    let mut h = harness(Canvas::new(&big, None, 32), 1.0);
    h.run();
    let glyphs = &h.state().glyphs;
    assert!(glyphs.atlas().pages().len() > 1, "small pages fill up");
    assert_eq!(glyphs.texture_count(), glyphs.atlas().pages().len());
}

#[test]
fn glyphs_are_rasterised_at_physical_pixels() {
    let one = total_coverage(&painted(1.0).state().glyphs) as f64;
    let two = total_coverage(&painted(2.0).state().glyphs) as f64;
    let ratio = two / one;
    assert!(
        (3.5..4.5).contains(&ratio),
        "twice the pixels each way: {ratio}"
    );
}

#[test]
fn rules_and_the_highlight_are_drawn() {
    let h = painted(1.0);
    let colors = PaintColors::from_visuals(&h.ctx.global_style().visuals);
    let rects: Vec<_> = shapes(&h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some(r.fill),
            _ => None,
        })
        .collect();
    assert!(rects.contains(&colors.ink), "the fraction bar");
    assert!(
        rects.contains(&colors.highlight),
        "the selection background"
    );
}

#[test]
fn paint_colors_follow_the_visuals() {
    for visuals in [egui::Visuals::dark(), egui::Visuals::light()] {
        let colors = PaintColors::from_visuals(&visuals);
        assert_eq!(colors.ink, visuals.text_color());
        assert_eq!(colors.highlight, visuals.selection.bg_fill);
    }
}

#[test]
fn ui_arrows_render_with_the_app_fonts() {
    // egui_kittest panics on a missing glyph by default; egui's own fonts lack these arrows.
    let mut h = Harness::builder()
        .with_context_setup(install_fonts)
        .build_ui(|ui| {
            ui.label("↑ ↓ ← →");
        });
    h.run();
}

#[test]
fn the_app_shows_a_formula() {
    let mut h = Harness::builder()
        .with_size([800.0, 600.0])
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, app: &mut AkinoApp| app.show(ui),
            AkinoApp::new().expect("app"),
        );
    h.run();
    assert!(h.state().glyphs().atlas().rasterized() > 0);
    assert!(h.state().glyphs().texture_count() > 0);
}
