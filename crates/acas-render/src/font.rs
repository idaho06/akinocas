//! The bundled math fonts. [`MathFont`] is the only source of font bytes in AkinoCAS, including
//! for `acas-app`'s rasteriser.

/// A bundled OpenType math font (it has a MATH table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MathFont {
    /// The font's display name, for example `"STIX Two Math"`.
    pub name: &'static str,
    /// The file name under `assets/fonts/`, as listed in `LICENSES.md`.
    pub file: &'static str,
    /// The font file's bytes, embedded at build time.
    pub bytes: &'static [u8],
}

impl MathFont {
    /// STIX Two Math (SIL OFL 1.1), the default.
    pub const STIX_TWO_MATH: MathFont = MathFont {
        name: "STIX Two Math",
        file: "STIXTwoMath-Regular.otf",
        bytes: include_bytes!("../assets/fonts/STIXTwoMath-Regular.otf"),
    };

    /// Latin Modern Math (GUST Font License).
    pub const LATIN_MODERN_MATH: MathFont = MathFont {
        name: "Latin Modern Math",
        file: "latinmodern-math.otf",
        bytes: include_bytes!("../assets/fonts/latinmodern-math.otf"),
    };

    /// New Computer Modern Math (GUST Font License).
    pub const NEW_COMPUTER_MODERN_MATH: MathFont = MathFont {
        name: "New Computer Modern Math",
        file: "NewCMMath-Regular.otf",
        bytes: include_bytes!("../assets/fonts/NewCMMath-Regular.otf"),
    };

    /// Every bundled font, the default first.
    pub fn bundled() -> &'static [MathFont] {
        const BUNDLED: [MathFont; 3] = [
            MathFont::STIX_TWO_MATH,
            MathFont::LATIN_MODERN_MATH,
            MathFont::NEW_COMPUTER_MODERN_MATH,
        ];
        &BUNDLED
    }

    /// The bundled font with this display name, if there is one.
    pub fn by_name(name: &str) -> Option<MathFont> {
        Self::bundled().iter().copied().find(|f| f.name == name)
    }
}

impl Default for MathFont {
    /// STIX Two Math.
    fn default() -> Self {
        MathFont::STIX_TWO_MATH
    }
}

/// A [`MathFont`] parsed once for layout, so [`crate::render`] does not reload it on every call.
pub struct LoadedFont {
    font: MathFont,
    math: formulary::MathFont<'static>,
}

impl LoadedFont {
    /// Parses `font` as a math font.
    pub fn new(font: MathFont) -> Result<Self, crate::RenderError> {
        let math =
            formulary::MathFont::new(font.bytes, 0).map_err(|e| crate::RenderError::Font {
                name: font.name.to_string(),
                reason: e.to_string(),
            })?;
        Ok(Self { font, math })
    }

    /// The font this was loaded from.
    pub fn font(&self) -> &MathFont {
        &self.font
    }

    /// The parsed font, for formulary.
    pub(crate) fn math(&self) -> &formulary::MathFont<'static> {
        &self.math
    }
}

impl std::fmt::Debug for LoadedFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedFont")
            .field("font", &self.font.name)
            .finish()
    }
}
