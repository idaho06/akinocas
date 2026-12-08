//! The window icon (implementation-plan P9.3b; ADR 0031): the placeholder icon
//! (`packaging/icon/akinocas.svg`) as raw 64×64 RGBA, embedded, so the window and the taskbar
//! show it on Linux and Windows without an image decoder. `just icon` regenerates it.

use eframe::egui;

/// The icon's side, in pixels.
pub const SIZE: u32 = 64;

/// The icon's pixels: `SIZE`×`SIZE` RGBA, row by row (`just icon` writes them).
const RGBA: &[u8] = include_bytes!("../assets/icon/akinocas-64.rgba");

/// The window icon: 64×64 RGBA.
pub fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: RGBA.to_vec(),
        width: SIZE,
        height: SIZE,
    }
}
