//! The app's UI fonts. egui's default fonts lack the arrows the UI uses (`↑ ↓ ← →`, spike S5
//! #11), so the bundled STIX Two Math is added as a fallback for every text family.

use eframe::egui;

/// Adds STIX Two Math as the last fallback of every font family of `ctx`.
pub fn install_fonts(ctx: &egui::Context) {
    let _ = ctx;
    todo!("P2.7b")
}
