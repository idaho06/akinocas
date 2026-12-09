//! The app's UI fonts. egui's default fonts lack the arrows the UI uses (`↑ ↓ ← →`, spike S5
//! #11), so the bundled STIX Two Math is added as a fallback for the proportional and monospace
//! families. Every bundled math font is also registered under its own name as a
//! [`egui::FontFamily::Name`], so text can be set in the configured math font by name (the
//! welcome screen, ADR 0036).

use acas_render::MathFont;
use eframe::egui;

/// The bundled proportional UI font.
const NOTO_SANS: &str = "Noto Sans";
/// The bundled monospace UI font.
const NOTO_SANS_MONO: &str = "Noto Sans Mono";
/// The bundled math font, the fallback of the UI families.
const STIX_TWO_MATH: &str = MathFont::STIX_TWO_MATH.name;

/// The bundled UI fonts: their egui names and their bytes.
const UI_FONT_DATA: [(&str, &[u8]); 2] = [
    (
        NOTO_SANS,
        include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    ),
    (
        NOTO_SANS_MONO,
        include_bytes!("../assets/fonts/NotoSansMono-Regular.ttf"),
    ),
];

/// Adds the bundled fonts to `ctx`: the UI fonts in the proportional and monospace families,
/// with STIX Two Math as their last fallback, and every bundled math font under its own
/// [`egui::FontFamily::Name`].
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::empty();
    for &(name, bytes) in &UI_FONT_DATA {
        defs.font_data
            .insert(name.to_owned(), egui::FontData::from_static(bytes).into());
    }
    for font in MathFont::bundled() {
        defs.font_data.insert(
            font.name.to_owned(),
            egui::FontData::from_static(font.bytes).into(),
        );
        defs.families.insert(
            egui::FontFamily::Name(font.name.into()),
            vec![font.name.to_owned()],
        );
    }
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
