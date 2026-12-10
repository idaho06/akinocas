//! AkinoCAS formula layout: the bundled math fonts and the MathML → display-list layout.
//! Rasterising belongs to `acas-app`.

mod font;
mod layout;

pub use font::{LoadedFont, MathFont};
pub use layout::{DisplayItem, DisplayList, RenderError, render};
