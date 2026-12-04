//! The application state and its egui UI: the entry list and the author line (P2.8).

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, ParseError, print_canonical};
use acas_render::{DisplayList, LoadedFont, MathFont, RenderError, render};
use acas_session::{Provenance, Session};
use eframe::egui;

use crate::keys::{KeyCommand, KeyLayer, Mode};
use crate::paint::{AtlasTextures, PaintColors, paint_list};

/// The id source of the author line's text field (`egui::Id::unique(AUTHOR_ID)`).
pub const AUTHOR_ID: &str = "author";

/// The em size formulas are typeset at in the UI (the preview and the entry list).
const FORMULA_SIZE: f32 = 22.0;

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
    /// The highlight the entry list last scrolled to, so it scrolls only when the highlight
    /// changes and the mouse wheel stays free otherwise.
    scrolled_to: Option<usize>,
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
            scrolled_to: None,
        })
    }

    /// Draws the whole window into `ui`, after running the keyboard layer on this frame's
    /// events.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.keyboard(&ctx);
        self.focus_author(&ctx);
        egui::Panel::bottom("author").show(ui, |ui| crate::author::show(self, ui));
        egui::CentralPanel::default().show(ui, |ui| crate::entries::show(self, ui));
    }

    /// The keyboard layer, before any widget: it takes this frame's events out of egui and gives
    /// back the ones it did not handle, then its commands are applied in order. In Home mode the
    /// focus move egui derived from Tab/arrows in its begin pass is cancelled, so no Home key
    /// moves the focus.
    fn keyboard(&mut self, ctx: &egui::Context) {
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let out = self.keys.process(events);
        ctx.input_mut(|i| i.events = out.kept);
        if self.keys.mode() == Mode::Home {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        for command in out.commands {
            self.apply(command);
        }
    }

    /// The focus of the author line (S5 #7): in Author mode the line holds the keyboard focus —
    /// a request can be lost, so it is repeated every frame until it holds; in Home mode it is
    /// surrendered.
    fn focus_author(&self, ctx: &egui::Context) {
        let author = egui::Id::unique(AUTHOR_ID);
        let focused = ctx.memory(|m| m.focused());
        match self.keys.mode() {
            Mode::Author if focused != Some(author) => {
                ctx.memory_mut(|m| m.request_focus(author));
                ctx.request_repaint();
            }
            Mode::Home if focused == Some(author) => {
                ctx.memory_mut(|m| m.surrender_focus(author));
            }
            _ => {}
        }
    }

    /// Applies one command of the keyboard layer.
    fn apply(&mut self, command: KeyCommand) {
        match command {
            KeyCommand::AuthorStart => {} // the focus step above focuses the author line
            KeyCommand::AuthorAccept => self.accept(),
            KeyCommand::AuthorCancel => self.author.clear(),
            KeyCommand::Simplify => {
                // P2.9: the simplify command is not wired up yet.
            }
            KeyCommand::NavPrev => self.navigate(|n, _len| n.saturating_sub(1).max(1)),
            KeyCommand::NavNext => self.navigate(|n, len| (n + 1).min(len)),
            KeyCommand::NavFirst => self.navigate(|_n, _len| 1),
            KeyCommand::NavLast => self.navigate(|_n, len| len),
        }
    }

    /// Enter on the author line: a non-blank text that parses is appended as a new entry (its
    /// input kept, C4) and highlighted; a text that does not parse stays in the line for fixing
    /// (the mode goes back to Author).
    fn accept(&mut self) {
        if self.author.trim().is_empty() {
            return;
        }
        match self.parse_author() {
            Ok(expr) => {
                let input = Some(self.author.clone());
                let id = self.session.append(expr, input, Provenance::Authored);
                self.highlight = self.session.position_of(id);
                self.author.clear();
            }
            Err(_) => self.keys.set_mode(Mode::Author),
        }
    }

    /// Moves the highlight with `f` (current position, entry count), clamped to `1..=len`; with
    /// no entries the highlight stays `None`.
    fn navigate(&mut self, f: impl FnOnce(usize, usize) -> usize) {
        let len = self.session.entries().len();
        self.highlight = if len == 0 {
            None
        } else {
            let current = self.highlight.unwrap_or(len).clamp(1, len);
            Some(f(current, len))
        };
    }

    /// The author line's text buffer, for the text field.
    pub(crate) fn author_mut(&mut self) -> &mut String {
        &mut self.author
    }

    /// Parses the author line's current text against the session's entries (`#n` references).
    pub(crate) fn parse_author(&self) -> Result<Expr, ParseError> {
        let context = ParseContext {
            entries: self.session.parse_entries(),
            ..Default::default()
        };
        parse(&self.author, &context)
    }

    /// How many entries the session has.
    pub(crate) fn entry_count(&self) -> usize {
        self.session.entries().len()
    }

    /// One entry row of the list: `#n:` then the typeset formula, on a selection background when
    /// highlighted, and scrolled into view then.
    pub(crate) fn entry_row(&mut self, ui: &mut egui::Ui, n: usize) {
        let Some(entry) = n.checked_sub(1).and_then(|i| self.session.entries().get(i)) else {
            return;
        };
        let rendered = render(&entry.expr, None, &self.font, FORMULA_SIZE);
        let fallback = print_canonical(&entry.expr);
        let highlighted = self.highlight == Some(n);
        let frame = if highlighted {
            egui::Frame::NONE.fill(ui.visuals().selection.bg_fill)
        } else {
            egui::Frame::NONE
        };
        let inner = frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("#{n}:"));
                match &rendered {
                    Ok(list) => self.paint_list_inline(ui, list),
                    Err(_) => {
                        ui.label(fallback.as_str());
                    }
                }
            });
        });
        if highlighted && self.scrolled_to != Some(n) {
            inner.response.scroll_to_me(None);
            self.scrolled_to = Some(n);
        }
    }

    /// The typeset form of `expr` at the cursor: laid out at [`FORMULA_SIZE`] and painted, or its
    /// canonical text if the layout fails.
    pub(crate) fn paint_expr(&mut self, ui: &mut egui::Ui, expr: &Expr) {
        match render(expr, None, &self.font, FORMULA_SIZE) {
            Ok(list) => self.paint_list_inline(ui, &list),
            Err(_) => {
                ui.label(print_canonical(expr));
            }
        }
    }

    /// Paints `list` inline at the cursor: a `(width, ascent + descent)` hover-sensing painter,
    /// its baseline-left corner at the allocated rect's left top plus the ascent.
    pub(crate) fn paint_list_inline(&mut self, ui: &mut egui::Ui, list: &DisplayList) {
        let size = egui::vec2(list.width, list.ascent + list.descent);
        let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
        let origin = response.rect.left_top() + egui::vec2(0.0, list.ascent);
        let colors = PaintColors::from_visuals(ui.visuals());
        paint_list(
            &painter,
            &mut self.glyphs,
            list,
            self.font.font(),
            origin,
            colors,
        );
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
