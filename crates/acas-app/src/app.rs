//! The application state and its egui UI: the entry list and the author line (P2.8).

use acas_render::{LoadedFont, MathFont, RenderError};
use acas_session::Session;
use eframe::egui;

use crate::keys::{KeyLayer, Mode};
use crate::paint::AtlasTextures;

/// The id source of the author line's text field (`egui::Id::unique(AUTHOR_ID)`).
pub const AUTHOR_ID: &str = "author";

/// The AkinoCAS window.
pub struct AkinoApp {
    font: LoadedFont,
    glyphs: AtlasTextures,
    keys: KeyLayer,
    session: Session,
    /// The highlighted entry's position (`n` of `#n`), if there are entries.
    highlight: Option<usize>,
    /// The author line's text.
    author: String,
}

impl AkinoApp {
    /// A new app with the default math font and an empty session. Fails only if a bundled font
    /// cannot be loaded.
    pub fn new() -> Result<Self, RenderError> {
        Ok(Self {
            font: LoadedFont::new(MathFont::default())?,
            glyphs: AtlasTextures::default(),
            keys: KeyLayer::new(),
            session: Session::new(),
            highlight: None,
            author: String::new(),
        })
    }

    /// Draws the whole window into `ui`, after running the keyboard layer on this frame's
    /// events.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let _ = (
            ui,
            &self.font,
            &mut self.keys,
            &mut self.highlight,
            &mut self.author,
        );
        todo!("P2.8b")
    }

    /// The glyph atlas and its textures.
    pub fn glyphs(&self) -> &AtlasTextures {
        &self.glyphs
    }

    /// The session (the entries).
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The highlighted entry's position (`n` of `#n`), if there are entries.
    pub fn highlighted(&self) -> Option<usize> {
        self.highlight
    }

    /// The author line's current text.
    pub fn author_text(&self) -> &str {
        &self.author
    }

    /// Which part of the window owns the keyboard.
    pub fn mode(&self) -> Mode {
        self.keys.mode()
    }
}

impl eframe::App for AkinoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
