//! The application state and its egui UI: the entry list, the author line (P2.8) and the
//! hard-wired Simplify key with its status line (P2.9).

use acas_engine::{
    AngleUnit, Assumption, CancelToken, Domain, Engine, EngineError, EngineOp, EngineRequest, Env,
    EvalSettings, ProcessRunner, SimplifyOptions, SyncRunner, WorkerCommand,
};
use acas_expr::{Expr, print_canonical};
use acas_render::{DisplayList, LoadedFont, MathFont, RenderError, render};
use acas_session::{Provenance, Session, SessionSettings};
use acas_symplex::SymplexEngine;
use eframe::egui;
use std::collections::BTreeMap;

use crate::keys::{KeyCommand, KeyLayer, Mode};
use crate::paint::{AtlasTextures, PaintColors, paint_list};

/// The id source of the author line's text field (`egui::Id::unique(AUTHOR_ID)`).
pub const AUTHOR_ID: &str = "author";

/// The em size formulas are typeset at in the UI (the preview and the entry list).
const FORMULA_SIZE: f32 = 22.0;

/// The time limit of an engine request, in milliseconds (ADR 0024 §6; a preference in P8.2). The
/// worker process enforces it; the request still blocks the UI thread until then (P4.4; the
/// background job arrives in P5.2 and P6.7).
pub const DEFAULT_TIME_LIMIT_MS: u64 = 30_000;

/// The engine's settings for a session's settings: domain and angle unit carry over, and each
/// assumption is read with `Assumption::parse`. An assumption it cannot read is an error.
/// (`acas-session` does not depend on `acas-engine`, so the app converts.)
pub fn eval_settings(settings: &SessionSettings) -> Result<EvalSettings, EngineError> {
    let domain = match settings.domain {
        acas_session::Domain::Real => Domain::Real,
        acas_session::Domain::Complex => Domain::Complex,
    };
    let angle_unit = match settings.angle_unit {
        acas_session::AngleUnit::Radian => AngleUnit::Radian,
        acas_session::AngleUnit::Degree => AngleUnit::Degree,
    };
    let assumptions = settings
        .assumptions
        .iter()
        .map(|text| Assumption::parse(text))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(EvalSettings {
        domain,
        angle_unit,
        assumptions,
    })
}

/// The AkinoCAS window, over a computer algebra engine (symplex by default; tests use
/// `acas_engine::FakeEngine`).
pub struct AkinoApp<E: Engine = SymplexEngine> {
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
    /// Runs engine requests in the UI thread; `None` when the engine could not start.
    runner: Option<SyncRunner<E>>,
    /// Why there is no engine, when `runner` is `None`.
    engine_error: Option<String>,
    /// A message for the status line (an engine error), shown until the next key command.
    message: Option<String>,
}

impl AkinoApp {
    /// A new app with the symplex engine in this process, the default math font and an empty
    /// session (tests; the executable uses [`AkinoApp::with_worker`]). Fails only if a bundled
    /// font cannot be loaded.
    pub fn new() -> Result<Self, RenderError> {
        Self::with_engine(SymplexEngine::new())
    }
}

impl AkinoApp<ProcessRunner> {
    /// The app the executable runs: the engine in a worker process started with
    /// [`crate::worker::command`]. See [`AkinoApp::with_worker_command`].
    pub fn with_worker() -> Result<Self, RenderError> {
        match crate::worker::command() {
            Ok(cmd) => Self::with_worker_command(cmd),
            Err(e) => Self::without_engine(format!("cannot find the app executable: {e}")),
        }
    }

    /// A new app whose engine is a worker started with `cmd`. If the worker cannot start, the app
    /// still opens, with no engine: the status line shows `engine not available: <reason>`, and
    /// `S` shows the same reason instead of sending a request. Fails only if a bundled font
    /// cannot be loaded.
    pub fn with_worker_command(cmd: WorkerCommand) -> Result<Self, RenderError> {
        match ProcessRunner::new(cmd) {
            Ok(runner) => Self::with_engine(runner),
            Err(e) => Self::without_engine(e.to_string()),
        }
    }

    /// A new app with no engine: the status line shows `engine not available: <reason>`, and `S`
    /// shows the same reason instead of sending a request. Fails only if a bundled font cannot
    /// be loaded.
    fn without_engine(reason: String) -> Result<Self, RenderError> {
        let message = format!("engine not available: {reason}");
        let mut app = Self::build(None, Some(reason))?;
        app.message = Some(message);
        Ok(app)
    }
}

impl<E: Engine> AkinoApp<E> {
    /// A new app over `engine`, with the default math font and an empty session. Fails only if a
    /// bundled font cannot be loaded.
    pub fn with_engine(engine: E) -> Result<Self, RenderError> {
        Self::build(Some(SyncRunner::new(engine)), None)
    }

    /// Builds the app around `runner` (`None` when the engine could not start, with
    /// `engine_error` as the reason), with the default math font and an empty session. Fails only
    /// if a bundled font cannot be loaded.
    fn build(
        runner: Option<SyncRunner<E>>,
        engine_error: Option<String>,
    ) -> Result<Self, RenderError> {
        Ok(Self {
            font: LoadedFont::new(MathFont::default())?,
            glyphs: AtlasTextures::default(),
            keys: KeyLayer::new(),
            session: Session::new(),
            highlight: None,
            author: String::new(),
            scrolled_to: None,
            runner,
            engine_error,
            message: None,
        })
    }

    /// Draws the whole window into `ui`, after running the keyboard layer on this frame's
    /// events.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.keyboard(&ctx);
        self.focus_author(&ctx);
        let status = self.status_text();
        let mut painter = FormulaPainter::new(&self.font, &mut self.glyphs);
        // Declared before the author panel so the status line is the lowest panel.
        egui::Panel::bottom("status").show(ui, |ui| crate::status::show(&status, ui));
        egui::Panel::bottom("author").show(ui, |ui| {
            crate::author::show(&mut self.author, &self.session, &mut painter, ui)
        });
        egui::CentralPanel::default().show(ui, |ui| {
            crate::entries::show(
                self.session.entries(),
                self.highlight,
                &mut self.scrolled_to,
                &mut painter,
                ui,
            )
        });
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

    /// Applies one command of the keyboard layer. The pending status-line message is cleared
    /// first, so it shows until the next key command.
    fn apply(&mut self, command: KeyCommand) {
        self.message = None;
        match command {
            KeyCommand::AuthorStart => {} // the focus step above focuses the author line
            KeyCommand::AuthorAccept => self.accept(),
            KeyCommand::AuthorCancel => self.author.clear(),
            KeyCommand::Simplify => self.simplify(),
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
        match crate::author::parse_author(&self.author, &self.session) {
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

    /// `S` in Home: simplifies the highlighted entry and appends the first result as a new
    /// highlighted entry. Hard-wired here, temporary until the Phase 5 command registry. With no
    /// highlighted entry, or a highlighted comment (which has no expression), it does nothing
    /// (no engine request); an engine error or an empty answer only sets the status-line
    /// message, keeping the highlight.
    fn simplify(&mut self) {
        let Some(n) = self.highlight else {
            return;
        };
        let Some(entry) = self.session.by_position(n) else {
            return;
        };
        let Some(expr) = entry.expr() else {
            return;
        };
        let input_id = entry.id;
        let settings = match eval_settings(self.session.settings()) {
            Ok(settings) => settings,
            Err(e) => {
                self.message = Some(format!("Simplify(#{n}): {e}"));
                return;
            }
        };
        let request = EngineRequest {
            op: EngineOp::Simplify {
                expr: expr.clone(),
                options: SimplifyOptions::default(),
            },
            env: Env::default(),
            settings,
            time_limit_ms: DEFAULT_TIME_LIMIT_MS,
        };
        let Some(runner) = self.runner.as_mut() else {
            let reason = self.engine_error.as_deref().unwrap_or("no engine");
            self.message = Some(format!("Simplify(#{n}): engine not available: {reason}"));
            return;
        };
        // The engine's answer as the entry to append, or why there is none.
        let result = runner
            .run(&request, &CancelToken::new())
            .map_err(|e| e.to_string())
            .and_then(|output| {
                output
                    .results
                    .into_iter()
                    .next()
                    .ok_or_else(|| "the engine gave no result".to_owned())
            });
        match result {
            Ok(expr) => {
                let id = self.session.append(
                    expr,
                    None,
                    Provenance::Command {
                        command: crate::status::SIMPLIFY_COMMAND.into(),
                        inputs: vec![input_id],
                        selection: None,
                        args: BTreeMap::new(),
                        settings: self.session.settings().clone(),
                    },
                );
                self.highlight = self.session.position_of(id);
            }
            Err(reason) => self.message = Some(format!("Simplify(#{n}): {reason}")),
        }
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

    /// The engine, for inspection (a `FakeEngine`'s requests in tests); `None` when it could
    /// not start.
    pub fn engine(&self) -> Option<&E> {
        self.runner.as_ref().map(SyncRunner::engine)
    }

    /// The status line's text: the pending message (an engine error) if there is one, else the
    /// highlighted entry's origin — `typed`, or `Simplify(#n)` (interaction.md §1).
    pub fn status_text(&self) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        self.highlight
            .and_then(|n| self.session.by_position(n))
            .map(|entry| crate::status::origin_text(&self.session, entry))
            .unwrap_or_default()
    }
}

/// The typesetting kit the views paint formulas with: the loaded font and the glyph atlas with
/// its textures.
pub(crate) struct FormulaPainter<'a> {
    font: &'a LoadedFont,
    glyphs: &'a mut AtlasTextures,
}

impl<'a> FormulaPainter<'a> {
    /// A painter over the app's `font` and `glyphs`.
    fn new(font: &'a LoadedFont, glyphs: &'a mut AtlasTextures) -> Self {
        Self { font, glyphs }
    }

    /// The typeset form of `expr` at the cursor: laid out at [`FORMULA_SIZE`] and painted, or its
    /// canonical text label if the layout fails.
    pub(crate) fn paint_expr(&mut self, ui: &mut egui::Ui, expr: &Expr) {
        let Ok(list) = self.layout(expr) else {
            ui.label(print_canonical(expr));
            return;
        };
        self.paint_list_inline(ui, &list, PaintColors::from_visuals(ui.visuals()));
    }

    /// `expr` laid out at [`FORMULA_SIZE`].
    pub(crate) fn layout(&self, expr: &Expr) -> Result<DisplayList, RenderError> {
        render(expr, None, self.font, FORMULA_SIZE)
    }

    /// Paints `list` inline at the cursor in `colors`: a `(width, ascent + descent)` hover-sensing
    /// painter, its baseline-left corner at the allocated rect's left top plus the ascent.
    pub(crate) fn paint_list_inline(
        &mut self,
        ui: &mut egui::Ui,
        list: &DisplayList,
        colors: PaintColors,
    ) {
        let (response, painter) = ui.allocate_painter(
            egui::vec2(list.width, list.ascent + list.descent),
            egui::Sense::hover(),
        );
        let origin = response.rect.left_top() + egui::vec2(0.0, list.ascent);
        paint_list(
            &painter,
            self.glyphs,
            list,
            self.font.font(),
            origin,
            colors,
        );
    }
}

impl<E: Engine> eframe::App for AkinoApp<E> {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
