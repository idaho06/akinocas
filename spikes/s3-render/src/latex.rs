//! latex-rust → display list (same coordinates as [`crate::layout`]).

use crate::layout::DisplayList;

/// Parses LaTeX math, lays it out in display style with latex-rust and flattens the box tree at
/// em size `size`. Errors: parse or layout errors of latex-rust.
pub fn latex_list(
    font: &latex_rust::MathFont,
    latex: &str,
    size: f32,
) -> Result<DisplayList, String> {
    let _ = (font, latex, size);
    todo!("S3.3")
}
