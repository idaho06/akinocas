//! The app's UI fonts. egui's default fonts lack the arrows the UI uses (`↑ ↓ ← →`), so the
//! bundled STIX Two Math is added as a fallback for the proportional and monospace families.
//! Every bundled math font is also registered under its own name as a
//! [`egui::FontFamily::Name`], so text can be set in the configured math font by name (the
//! welcome screen).

use acas_render::MathFont;
use eframe::egui;

/// The bundled proportional UI font.
const NOTO_SANS: &str = "Noto Sans";
/// The bundled bold face of the proportional UI font: egui has no synthetic bold, so bold text
/// in a comment uses [`bold_family`].
const NOTO_SANS_BOLD: &str = "Noto Sans Bold";
/// The bundled monospace UI font.
const NOTO_SANS_MONO: &str = "Noto Sans Mono";
/// The bundled math font, the fallback of the UI families.
const STIX_TWO_MATH: &str = MathFont::STIX_TWO_MATH.name;

/// The bundled UI fonts: their egui names and their bytes.
const UI_FONT_DATA: [(&str, &[u8]); 3] = [
    (
        NOTO_SANS,
        include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    ),
    (
        NOTO_SANS_BOLD,
        include_bytes!("../assets/fonts/NotoSans-Bold.ttf"),
    ),
    (
        NOTO_SANS_MONO,
        include_bytes!("../assets/fonts/NotoSansMono-Regular.ttf"),
    ),
];

/// The family of the bold proportional face, with the same fallback as the proportional family.
pub fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name(NOTO_SANS_BOLD.into())
}

/// Adds the bundled fonts to `ctx`: the UI fonts in the proportional and monospace families,
/// with STIX Two Math as their last fallback, the bold face as [`bold_family`], and every
/// bundled math font under its own [`egui::FontFamily::Name`].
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
        bold_family(),
        vec![NOTO_SANS_BOLD.to_owned(), STIX_TWO_MATH.to_owned()],
    );
    defs.families.insert(
        egui::FontFamily::Monospace,
        vec![NOTO_SANS_MONO.to_owned(), STIX_TWO_MATH.to_owned()],
    );
    ctx.set_fonts(defs);
}
