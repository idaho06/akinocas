//! The renderer-independent display list, and formulary → display list.
//!
//! Coordinates: x to the right, y **down**, the formula's baseline at y = 0, origin at its left
//! edge. Every length is in the unit of the `size` passed in (the em size): glyph `size` is the
//! size to rasterize that glyph at (smaller inside scripts).

/// One drawable.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A glyph of the math font by glyph id, at its baseline origin.
    Glyph { id: u16, x: f32, y: f32, size: f32 },
    /// A filled rectangle (fraction bar, radical overbar, …); `(x, y)` is the top-left corner.
    Rule { x: f32, y: f32, w: f32, h: f32 },
    /// A highlight fill behind part of the formula; `(x, y)` is the top-left corner. Items are in
    /// painter's order, so a background comes before what it sits behind.
    Background { x: f32, y: f32, w: f32, h: f32 },
}

/// A laid-out formula.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayList {
    pub width: f32,
    /// Height above the baseline (positive).
    pub ascent: f32,
    /// Depth below the baseline (positive).
    pub descent: f32,
    pub items: Vec<Item>,
}

/// Parses a MathML document and lays it out with formulary at em size `size`.
/// Errors: malformed XML or a non-`<math>` root (formulary's recoveries are not errors).
pub fn formulary_list(
    font: &formulary::MathFont,
    mathml: &str,
    size: f32,
) -> Result<DisplayList, String> {
    let root = formulary::parse(mathml).map_err(|e| e.to_string())?;
    let laid = formulary::layout(&root, font, &formulary::LayoutOptions { font_size: size });
    let items = laid
        .items
        .into_iter()
        .filter_map(|item| match item {
            formulary::Item::Glyph { id, x, y, size, .. } => Some(Item::Glyph {
                id: id.0,
                x,
                y,
                size,
            }),
            formulary::Item::Rule { x, y, w, h, .. } => Some(Item::Rule { x, y, w, h }),
            formulary::Item::Background { x, y, w, h, .. } => Some(Item::Background { x, y, w, h }),
            // `formulary::Item` is non_exhaustive: skip anything newer.
            _ => None,
        })
        .collect();
    Ok(DisplayList {
        width: laid.width,
        ascent: laid.ascent,
        descent: laid.descent,
        items,
    })
}
