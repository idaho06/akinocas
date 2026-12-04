//! The app's UI fonts. egui's default fonts lack the arrows the UI uses (`↑ ↓ ← →`, spike S5
//! #11), so the bundled STIX Two Math is added as a fallback for every text family.

use acas_render::MathFont;
use eframe::egui;

/// The bundled proportional UI font.
const NOTO_SANS: &str = "Noto Sans";
/// The bundled monospace UI font.
const NOTO_SANS_MONO: &str = "Noto Sans Mono";
/// The bundled math font, the fallback of every family.
const STIX_TWO_MATH: &str = "STIX Two Math";

/// Adds STIX Two Math as the last fallback of every font family of `ctx`.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::empty();
    defs.font_data.insert(
        NOTO_SANS.to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSans-Regular.ttf")).into(),
    );
    defs.font_data.insert(
        NOTO_SANS_MONO.to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansMono-Regular.ttf"))
            .into(),
    );
    defs.font_data.insert(
        STIX_TWO_MATH.to_owned(),
        egui::FontData::from_static(MathFont::STIX_TWO_MATH.bytes).into(),
    );
    defs.families.insert(
        egui::FontFamily::Proportional,
        vec![NOTO_SANS.to_owned(), STIX_TWO_MATH.to_owned()],
    );
    defs.families.insert(
        egui::FontFamily::Monospace,
        vec![NOTO_SANS_MONO.to_owned(), STIX_TWO_MATH.to_owned()],
    );
    ctx.set_fonts(defs);
}
