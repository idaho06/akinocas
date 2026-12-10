//! The window icon: the placeholder icon as raw 64×64 RGBA, embedded, so the window and the
//! taskbar show it on Linux and Windows without an image decoder.

use eframe::egui;

/// The icon's side, in pixels.
pub const SIZE: u32 = 64;

/// The icon's pixels: `SIZE`×`SIZE` RGBA, row by row.
const RGBA: &[u8] = include_bytes!("../assets/icon/akinocas-64.rgba");

/// The window icon: 64×64 RGBA.
pub fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: RGBA.to_vec(),
        width: SIZE,
        height: SIZE,
    }
}
