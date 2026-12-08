//! The window icon (implementation-plan P9.3b; ADR 0031): the placeholder icon
//! (`packaging/icon/akinocas.svg`) as raw 64×64 RGBA, embedded, so the window and the taskbar
//! show it on Linux and Windows without an image decoder. `just icon` regenerates it.

use eframe::egui;

/// The icon's side, in pixels.
pub const SIZE: u32 = 64;

/// The window icon: 64×64 RGBA.
pub fn window_icon() -> egui::IconData {
    todo!("P9.3b: the embedded window icon")
}
