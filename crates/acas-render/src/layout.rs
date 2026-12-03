//! Expression → MathML (`acas_expr::print_mathml`) → formulary layout → [`DisplayList`].
//!
//! Coordinates: x to the right, y **down**, the formula's baseline at y = 0, origin at its left
//! edge. Lengths are in the unit of the `size` passed to [`render`] (the em size).

use crate::MathFont;
use acas_expr::{Expr, Path};

/// One drawable, in painter's order.
#[derive(Clone, Debug, PartialEq)]
pub enum DisplayItem {
    /// A glyph of the math font by glyph id, at its baseline origin, to be rasterised at `size`
    /// (smaller inside scripts).
    Glyph {
        /// Glyph id in the font.
        id: u16,
        /// Baseline origin, x.
        x: f32,
        /// Baseline origin, y.
        y: f32,
        /// The size to rasterise this glyph at.
        size: f32,
    },
    /// A filled rectangle (fraction bar, radical overbar, …); `(x, y)` is the top-left corner.
    Rule {
        /// Left edge.
        x: f32,
        /// Top edge.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
    },
    /// The highlight behind the selected subexpression; `(x, y)` is the top-left corner. It
    /// comes before the items it sits behind.
    Background {
        /// Left edge.
        x: f32,
        /// Top edge.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
    },
}

/// A laid-out formula.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayList {
    /// Advance width.
    pub width: f32,
    /// Height above the baseline (positive).
    pub ascent: f32,
    /// Depth below the baseline (positive).
    pub descent: f32,
    /// The drawables, in painter's order.
    pub items: Vec<DisplayItem>,
}

/// Why a formula could not be laid out. Both are bugs with the bundled fonts and the MathML
/// printer, but they are reported, not panicked on.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// The font could not be loaded as a math font.
    #[error("font {name} cannot be used: {reason}")]
    Font {
        /// The font's display name.
        name: String,
        /// formulary's message.
        reason: String,
    },
    /// The printed MathML was rejected.
    #[error("invalid MathML: {0}")]
    MathMl(String),
}

/// Lays out `expr` with `font` at em size `size`, highlighting `selection` if given.
pub fn render(
    expr: &Expr,
    selection: Option<&Path>,
    font: &MathFont,
    size: f32,
) -> Result<DisplayList, RenderError> {
    let _ = (expr, selection, font, size);
    todo!()
}
