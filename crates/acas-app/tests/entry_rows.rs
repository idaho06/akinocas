//! How an entry row looks (owner's check of P2.9 on Linux, 2026-12-04): the highlighted formula is
//! inked in the selection's text colour (readable on the selection background), and the `#n:`
//! label sits on the formula's baseline.

mod common;
use common::*;

use eframe::egui::{Color32, Shape};

fn ink_colours(h: &App) -> Vec<Color32> {
    let mut colours: Vec<Color32> = glyph_meshes(h)
        .iter()
        .flat_map(|m| m.vertices.iter().map(|v| v.color))
        .collect();
    colours.sort_by_key(|c| c.to_array());
    colours.dedup();
    colours
}

/// The baseline (y, in points) of the text shape that shows exactly `text`.
fn text_baseline(h: &App, text: &str) -> f32 {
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
