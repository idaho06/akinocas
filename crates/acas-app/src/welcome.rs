//! The welcome screen: when the app starts without a session
//! file, the entry list's space shows a welcome text in the interface language — the app name
//! and version big and centered, the copyright, the license, the main libraries with their
//! licenses (symplex, the CAS engine, first) and a dedication — set in the configured math
//! font. Any first user action (a key, a click, a wheel step) dismisses it; [`crate::app::AkinoApp`]
//! clears the flag when it sees such an event.

use acas_i18n::Lang;
use eframe::egui;

/// One line of the welcome screen: its text and its size as a multiple of the math size (the
/// configured `math_size` at zoom step 0).
#[derive(Clone, Debug, PartialEq)]
pub struct WelcomeLine {
    /// The line's text; empty lines are spacing.
    pub text: String,
    /// The line's size as a multiple of the math size.
    pub scale: f32,
    /// When set, the line is a hyperlink to this URL.
    pub url: Option<String>,
}

/// The main libraries AkinoCAS is built with, with their licenses — the CAS engine first.
/// The list: no rfd, clap, winit, toml or directories.
pub fn libraries() -> &'static [(&'static str, &'static str)] {
    &[
        ("symplex", "MIT OR Apache-2.0"),
        ("egui / eframe", "MIT OR Apache-2.0"),
        ("egui_plot", "MIT OR Apache-2.0"),
        ("formulary", "MIT OR Apache-2.0"),
        ("skrifa", "MIT OR Apache-2.0"),
        ("tiny-skia", "BSD-3-Clause"),
        ("num-bigint / num-rational", "MIT OR Apache-2.0"),
    ]
}

/// The bundled fonts, with their licenses.
pub fn bundled_fonts() -> &'static [(&'static str, &'static str)] {
    &[
        ("Noto Sans / Noto Sans Mono", "SIL OFL 1.1"),
        ("STIX Two Math", "SIL OFL 1.1"),
        ("Latin Modern Math", "GUST Font License"),
        ("New Computer Modern Math", "GUST Font License"),
    ]
}

/// The copyright line.
const COPYRIGHT: &str = "Copyright ©︎ 2026 César (Idaho06) Rodríguez Moreno";

/// The GitHub repository, linked after the copyright line.
const REPO: &str = "https://github.com/idaho06/akinocas";

/// The license line.
const LICENSE: &str = "GPL-3.0-or-later";

/// The dedication line.
const DEDICATION: &str = "To my lovely daughters, Raquel and Ester";

/// The size of the library and font list entries, as a multiple of the math size: smaller than
/// the body text.
const LIST_SCALE: f32 = 0.5;

/// One line with `text` at `scale`.
fn line(text: impl Into<String>, scale: f32) -> WelcomeLine {
    WelcomeLine {
        text: text.into(),
        scale,
        url: None,
    }
}

/// One hyperlink line showing `text`, at `scale`.
fn link(text: impl Into<String>, url: &str, scale: f32) -> WelcomeLine {
    WelcomeLine {
        text: text.into(),
        scale,
        url: Some(url.to_owned()),
    }
}

/// The welcome screen's lines in `lang`, in order: the name (biggest) and the version, the
/// copyright, the repository link and the license, the libraries, the bundled fonts a bit
/// separated, and the dedication. The version line and the two headings are the
/// `app-version`, `app-built-with` and `app-bundled-fonts` messages; product names, licences,
/// the copyright, the link and the dedication do not follow the language.
pub fn lines(lang: Lang) -> Vec<WelcomeLine> {
    let mut lines = vec![
        line("AkinoCAS", 2.5),
        line(
            acas_i18n::format_or(
                lang,
                "app-version",
                &[("version", env!("CARGO_PKG_VERSION"))],
                concat!("Version ", env!("CARGO_PKG_VERSION")),
            ),
            1.6,
        ),
        line("", 1.0),
        line(COPYRIGHT, 1.0),
        link(REPO, REPO, 1.0),
        line(LICENSE, 1.0),
        line("", 1.0),
        line(
            acas_i18n::text_or(lang, "app-built-with", "Built with:"),
            1.0,
        ),
    ];
    for (name, license) in libraries() {
        lines.push(line(format!("{name} — {license}"), LIST_SCALE));
    }
    lines.push(line("", 1.5));
    lines.push(line(
        acas_i18n::text_or(lang, "app-bundled-fonts", "Bundled fonts:"),
        1.0,
    ));
    for (name, license) in bundled_fonts() {
        lines.push(line(format!("{name} — {license}"), LIST_SCALE));
    }
    lines.push(line("", 1.0));
    lines.push(line(DEDICATION, 1.0));
    lines
}

/// Draws the welcome screen into `ui` (the entry list's central panel): every line of
/// [`lines`] in `lang` centered, in the math font `font_name` at `math_size * line.scale`
/// points, in a vertical scroll area for small windows.
pub(crate) fn show(ui: &mut egui::Ui, font_name: &'static str, math_size: f32, lang: Lang) {
    let family = egui::FontFamily::Name(font_name.into());
    egui::ScrollArea::vertical()
        .id_salt("welcome")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(ui.available_height() * 0.08);
            ui.vertical_centered(|ui| {
                for line in lines(lang) {
                    if line.text.is_empty() {
                        ui.add_space(math_size * 0.5 * line.scale);
                    } else {
                        let text = egui::RichText::new(&line.text)
                            .family(family.clone())
                            .size(math_size * line.scale);
                        if let Some(url) = &line.url {
                            ui.hyperlink_to(text, url.clone());
                        } else {
                            ui.add(egui::Label::new(text).wrap());
                        }
                    }
                }
            });
        });
}
