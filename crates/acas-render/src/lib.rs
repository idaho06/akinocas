//! AkinoCAS formula layout (architecture.md §4.5; ADR 0016): the bundled math fonts and the
//! MathML → display-list layout. Rasterising belongs to `acas-app`.
//!
//! The fonts and their licences live in `assets/fonts/` (see `LICENSES.md` there).

mod font;
mod layout;

pub use font::{LoadedFont, MathFont};
pub use layout::{DisplayItem, DisplayList, RenderError, render};
