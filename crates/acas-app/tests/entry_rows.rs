//! How an entry row looks (owner's check of P2.9 on Linux, 2026-12-04): the highlighted formula is
//! inked in the selection's text colour (readable on the selection background), and the `#n:`
//! label sits on the formula's baseline.

use acas_app::app::AkinoApp;
use acas_app::fonts::install_fonts;
use eframe::egui::{self, Color32, Event, Key, Modifiers, Shape, TextureId};
use egui_kittest::Harness;

fn app() -> Harness<'static, AkinoApp> {
    Harness::builder()
        .with_size([900.0, 600.0])
        .with_max_steps(40)
        .with_context_setup(install_fonts)
        .build_ui_state(
            |ui, app: &mut AkinoApp| app.show(ui),
            AkinoApp::new().expect("app"),
        )
}

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn press_with(h: &mut Harness<'_, AkinoApp>, key: Key, text: Option<&str>) {
    h.event(key_event(key, true));
    if let Some(t) = text {
        h.event(Event::Text(t.into()));
    }
    h.event(key_event(key, false));
    h.run_steps(3);
}

/// `A`, the text, `Enter`.
fn author(h: &mut Harness<'_, AkinoApp>, input: &str) {
    press_with(h, Key::A, Some("a"));
    for c in input.chars() {
        h.event(Event::Text(c.to_string()));
    }
    h.run_steps(3);
    press_with(h, Key::Enter, None);
}

/// Every shape of the last frame, nested `Shape::Vec`s flattened.
fn shapes(h: &Harness<'_, AkinoApp>) -> Vec<Shape> {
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

/// The glyph meshes of formulas (egui's own font texture is `Managed(0)`), in paint order.
fn glyph_meshes(h: &Harness<'_, AkinoApp>) -> Vec<egui::Mesh> {
    shapes(h)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Mesh(m) if m.texture_id != TextureId::Managed(0) => Some((*m).clone()),
            _ => None,
        })
        .collect()
}

fn ink_colours(h: &Harness<'_, AkinoApp>) -> Vec<Color32> {
    let mut colours: Vec<Color32> = glyph_meshes(h)
        .iter()
        .flat_map(|m| m.vertices.iter().map(|v| v.color))
        .collect();
    colours.sort_by_key(|c| c.to_array());
    colours.dedup();
    colours
}

/// The baseline (y, in points) of the text shape that shows exactly `text`.
fn text_baseline(h: &Harness<'_, AkinoApp>, text: &str) -> f32 {
    shapes(h)
        .into_iter()
        .find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == text => {
                let row = t.galley.rows.first()?;
                let glyph = row.row.glyphs.first()?;
                Some(t.pos.y + row.pos.y + glyph.pos.y)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text shape {text:?}"))
}

#[test]
fn the_highlighted_formula_is_inked_in_the_selection_text_colour() {
    let mut h = app();
    author(&mut h, "x+1");
    let visuals = h.ctx.global_style().visuals.clone();
    assert_eq!(h.state().highlighted(), Some(1));
    assert_eq!(ink_colours(&h), [visuals.selection.stroke.color]);
}

#[test]
fn other_formulas_keep_the_text_colour() {
    let mut h = app();
    author(&mut h, "x+1");
    author(&mut h, "y");
    let visuals = h.ctx.global_style().visuals.clone();
    assert_eq!(h.state().highlighted(), Some(2));
    let colours = ink_colours(&h);
    assert!(colours.contains(&visuals.text_color()), "{colours:?}");
    assert!(
        colours.contains(&visuals.selection.stroke.color),
        "{colours:?}"
    );
    assert_eq!(colours.len(), 2);
}

#[test]
fn the_label_sits_on_the_formulas_baseline() {
    // `x + 1/y`: the fraction makes the formula taller than the label; its first glyph, `x`,
    // sits on the baseline, so the bottom of its mask is the baseline (within a pixel).
    let mut h = app();
    author(&mut h, "x+1/y");
    let label = text_baseline(&h, "#1:");
    let x = glyph_meshes(&h)
        .first()
        .map(|m| m.vertices.iter().map(|v| v.pos.y).fold(f32::MIN, f32::max))
        .expect("the x glyph");
    assert!(
        (label - x).abs() <= 1.5,
        "label baseline {label} vs formula baseline {x}"
    );
}
