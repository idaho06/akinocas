//! The plot pane's pictures (implementation-plan P8.4b, P8.5; ADR 0029 §13–§14): the SVG of
//! its curves and the PNG of its pixels.
//!
//! - **SVG** (`Effect::ExportPlot { format: Svg }`): the plot's curves are sampled at the pane's
//!   size in pixels (or 800×600 while the pane is hidden) over the session's view, then
//!   [`acas_plot::svg::render`] draws them with the pane's palette, its legend names and the
//!   view's grid flag; the text goes through `acas_session::write_atomic`.
//! - **PNG** (`Effect::ExportPlot { format: Png }`) and **Copy plot as image**
//!   (`Effect::CopyPlotImage`): the app asks egui for a screenshot
//!   (`Context::request_screenshot`); when it arrives, [`png_of`] crops it to the pane's rect
//!   and encodes it, or the cropped image goes to `Context::copy_image`.
//! - Each export ends in `Action::FileWritten(ExportPlot, path)` or
//!   `Action::FileFailed(ExportPlot, path, message)`.

use eframe::egui::{ColorImage, Rect};

/// The part of the screenshot `image` under `rect` (in points, `pixels_per_point` pixels each),
/// encoded as an 8-bit RGBA PNG.
pub fn png_of(image: &ColorImage, rect: Rect, pixels_per_point: f32) -> Result<Vec<u8>, String> {
    let _ = (image, rect, pixels_per_point);
    todo!("P8.4b")
}
