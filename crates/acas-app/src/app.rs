//! The application window and its egui UI (architecture.md §4.6; ADR 0016, 0017, 0026 §5): the
//! entry list, the author line (P2.8) and the status line (P2.9). The egui-free logic lives in
//! `acas-commands` (`AppState` + `update()`) and `acas-keys` (`KeyMachine`): this frame's egui
//! events go through the key machine, the commands it recognises through `update()`, and the
//! engine jobs the effects ask for through the runner, synchronously (ADR 0026 §3).

use std::sync::Arc;

use acas_commands::{Action, AppState, Mode, Registry};
use acas_engine::{Engine, ProcessRunner, SyncRunner, WorkerCommand};
use acas_expr::{Expr, Path};
use acas_keys::{KeyMachine, KeyMap, KeyOutcome};
use acas_render::{DisplayList, LoadedFont, MathFont, RenderError};
use acas_session::{Entry, Session};
use acas_symplex::SymplexEngine;
use eframe::egui;

use crate::author::Preview;
use crate::entries::{EntryRows, ScrolledTo};
use crate::layout_cache::LayoutCache;
use crate::paint::{AtlasTextures, PaintColors, paint_list};

/// The id source of the author line's text field (`egui::Id::unique(AUTHOR_ID)`).
pub const AUTHOR_ID: &str = "author";

/// The em size formulas are typeset at in the UI (the preview and the entry list).
const FORMULA_SIZE: f32 = 22.0;

/// The AkinoCAS window, over a computer algebra engine (symplex by default; tests use
/// `acas_engine::FakeEngine`).
pub struct AkinoApp<E: Engine = SymplexEngine> {
    font: LoadedFont,
    glyphs: AtlasTextures,
    /// The egui-free app state (acas-commands): the session, the mode, the highlight, the
    /// author line's text and the status-line message.
    state: AppState,
    /// The command registry: the status line's display names and the default key sequences.
    registry: Registry,
    /// The key map built from the registry's default key sequences.
    keymap: KeyMap,
    /// The transient key state (acas-keys): the pending prefix, the text swallow, Alt alone.
    machine: KeyMachine,
    /// The entry list's scroll memory: the highlight and the selected part it last scrolled
    /// to, so they scroll only when they change and the mouse wheel stays free otherwise.
    scrolled_to: ScrolledTo,
    /// The layout cache (P6.9): every entry's formula laid out at most once per selection, plus
    /// the counter [`Self::layouts`] reports.
    cache: LayoutCache,
    /// The author preview's cached state (P6.9): the last preview, keyed by the author text and
    /// the session's entry count.
    preview: Option<Preview>,
    /// The entry list's cached label metrics (P6.9), for the row heights.
    rows: EntryRows,
    /// Runs engine requests in the UI thread; `Err` is why there is no engine (the engine could
    /// not start).
    runner: Result<SyncRunner<E>, String>,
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

    /// A new app whose engine is a worker started with `cmd`. If the worker cannot start, the
    /// app still opens, with no engine: the status line shows `engine not available: <reason>`,
    /// and an engine command shows the same reason instead of sending a request. Fails only if
    /// a bundled font cannot be loaded.
    pub fn with_worker_command(cmd: WorkerCommand) -> Result<Self, RenderError> {
        match ProcessRunner::new(cmd) {
            Ok(runner) => Self::with_engine(runner),
            Err(e) => Self::without_engine(e.to_string()),
        }
    }

    /// A new app with no engine: the status line shows `engine not available: <reason>`, and an
    /// engine command shows the same reason instead of sending a request. Fails only if a
    /// bundled font cannot be loaded.
    fn without_engine(reason: String) -> Result<Self, RenderError> {
        let message = format!("engine not available: {reason}");
        let mut app = Self::build(Err(reason))?;
        app.state.message = Some(message);
        Ok(app)
    }
}

impl<E: Engine> AkinoApp<E> {
    /// A new app over `engine`, with the default math font and an empty session. Fails only if a
    /// bundled font cannot be loaded.
    pub fn with_engine(engine: E) -> Result<Self, RenderError> {
        Self::build(Ok(SyncRunner::new(engine)))
    }

    /// Builds the app around `runner` (`Err` when the engine could not start, with the reason),
    /// with the default math font, an empty session, the built-in command registry and its
    /// default key map. Fails only if a bundled font cannot be loaded.
    fn build(runner: Result<SyncRunner<E>, String>) -> Result<Self, RenderError> {
        let registry = Registry::builtin();
        let keymap = KeyMap::defaults(&registry);
        Ok(Self {
            font: LoadedFont::new(MathFont::default())?,
            glyphs: AtlasTextures::default(),
            state: AppState::new(),
            registry,
            keymap,
            machine: KeyMachine::new(),
            scrolled_to: ScrolledTo::new(),
            cache: LayoutCache::new(),
            preview: None,
            rows: EntryRows::new(),
            runner,
        })
    }

    /// Draws the whole window into `ui`, after running the key machine on this frame's
    /// events.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.keyboard(&ctx);
        self.focus_author(&ctx);
        let status = self.status_text();
        let mut painter = FormulaPainter::new(&self.font, &mut self.glyphs, &mut self.cache);
        // Declared before the author panel so the status line is the lowest panel.
        egui::Panel::bottom("status").show(ui, |ui| crate::status::show(&status, ui));
        egui::Panel::bottom("author").show(ui, |ui| {
            crate::author::show(
                &mut self.state.author,
                &self.state.session,
                &mut self.preview,
                &mut painter,
                ui,
            )
        });
        egui::CentralPanel::default().show(ui, |ui| {
            crate::entries::show(
                &self.state,
                &mut self.scrolled_to,
                &mut self.rows,
                &mut painter,
                ui,
            )
        });
    }

    /// The key adapter, before any widget: each of this frame's events goes to the key machine
    /// with the mode current at that point (a command may change it mid-frame) — a command runs
    /// through [`Self::dispatch`], a pending prefix or a consumed event is dropped, and a passed
    /// event goes back to egui. Afterwards, outside Author mode, the focus move egui derived from
    /// Tab/arrows in its begin pass is cancelled, so no key moves the focus.
    fn keyboard(&mut self, ctx: &egui::Context) {
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let mut kept = Vec::with_capacity(events.len());
        for event in events {
            match crate::input::key_event(&event) {
                Some(key_event) => {
                    let mode = self.state.mode;
                    match self.machine.feed(mode, &self.keymap, &key_event) {
                        KeyOutcome::Command(id) => self.dispatch(Action::Run(id)),
                        KeyOutcome::Pending | KeyOutcome::Consumed => {}
                        KeyOutcome::Pass => kept.push(event),
                    }
                }
                None => kept.push(event),
            }
        }
        ctx.input_mut(|i| i.events = kept);
        if self.state.mode != Mode::Author {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
    }

    /// Applies `action` to the state with `update()` and runs the effects it returns — the engine
    /// jobs synchronously through the runner (ADR 0026 §3).
    fn dispatch(&mut self, action: Action) {
        crate::runtime::dispatch(&mut self.state, &self.registry, &mut self.runner, action);
    }

    /// The focus of the author line (S5 #7): in Author mode the line holds the keyboard focus —
    /// a request can be lost, so it is repeated every frame until it holds; in any other mode
    /// the line's focus is surrendered.
    fn focus_author(&self, ctx: &egui::Context) {
        let author = egui::Id::unique(AUTHOR_ID);
        let focused = ctx.memory(|m| m.focused());
        if self.state.mode == Mode::Author {
            if focused != Some(author) {
                ctx.memory_mut(|m| m.request_focus(author));
                ctx.request_repaint();
            }
        } else if focused == Some(author) {
            ctx.memory_mut(|m| m.surrender_focus(author));
        }
    }

    /// How many times a formula was laid out (MathML, parse and layout) since the app started:
    /// the entries and the author preview. A repaint that changes nothing adds none (P6.9).
    pub fn layouts(&self) -> u64 {
        self.cache.layouts()
    }

    /// Whether an engine job is running (P6.7b: the engine works on its own thread).
    pub fn busy(&self) -> bool {
        self.state.busy()
    }

    /// Every engine request the app has sent, in order (for tests: the engine itself lives on
    /// its own thread from P6.7b on).
    pub fn requests(&self) -> &[acas_engine::EngineRequest] {
        todo!("P6.7b")
    }

    /// The glyph atlas and its textures.
    pub fn glyphs(&self) -> &AtlasTextures {
        &self.glyphs
    }

    /// The session (the entries).
    pub fn session(&self) -> &Session {
        &self.state.session
    }

    /// The highlighted entry's position (`n` of `#n`), if there are entries.
    pub fn highlighted(&self) -> Option<usize> {
        self.state.highlighted_position()
    }

    /// The author line's current text.
    pub fn author_text(&self) -> &str {
        &self.state.author
    }

    /// Which part of the window owns the keyboard.
    pub fn mode(&self) -> Mode {
        self.state.mode
    }

    /// The engine, for inspection (a `FakeEngine`'s requests in tests); `None` when it could
    /// not start.
    pub fn engine(&self) -> Option<&E> {
        self.runner.as_ref().ok().map(SyncRunner::engine)
    }

    /// The status line's text: the pending message (an engine error) if there is one, else the
    /// highlighted entry's origin — `typed`, or `Simplify(#n)` (interaction.md §1).
    pub fn status_text(&self) -> String {
        self.state.status_text(&self.registry)
    }
}

/// The typesetting kit the views paint formulas with: the loaded font, the glyph atlas with
/// its textures, and the layout cache the formulas are laid out into once.
pub(crate) struct FormulaPainter<'a> {
    font: &'a LoadedFont,
    glyphs: &'a mut AtlasTextures,
    cache: &'a mut LayoutCache,
}

impl<'a> FormulaPainter<'a> {
    /// A painter over the app's `font`, `glyphs` and layout `cache`.
    fn new(
        font: &'a LoadedFont,
        glyphs: &'a mut AtlasTextures,
        cache: &'a mut LayoutCache,
    ) -> Self {
        Self {
            font,
            glyphs,
            cache,
        }
    }

    /// The cached laid-out form of `entry`'s formula at `selection` (`None` = no selection, a
    /// root path = the whole entry): laid out at [`FORMULA_SIZE`] and counted on the first use
    /// of the key, cached after; `None` for a comment or a failed layout — the failure is
    /// cached too, so it is not retried on every frame (P6.9).
    pub(crate) fn entry_list(
        &mut self,
        entry: &Entry,
        selection: Option<&Path>,
    ) -> Option<Arc<DisplayList>> {
        self.cache
            .entry_list(entry, selection, self.font, FORMULA_SIZE)
    }

    /// Lays out `expr` at [`FORMULA_SIZE`] now — the author preview — counting it in the cache;
    /// `None` when the layout fails.
    pub(crate) fn layout_preview(&mut self, expr: &Expr) -> Option<Arc<DisplayList>> {
        self.cache.layout(expr, None, self.font, FORMULA_SIZE)
    }

    /// Paints `list` inline at the cursor in `colors`: a `(width, ascent + descent)`
    /// hover-sensing painter, its baseline-left corner at the allocated rect's left top plus
    /// the ascent. Returns that origin (the baseline-left corner in screen coordinates).
    pub(crate) fn paint_list_inline(
        &mut self,
        ui: &mut egui::Ui,
        list: &DisplayList,
        colors: PaintColors,
    ) -> egui::Pos2 {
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
        origin
    }
}

impl<E: Engine> eframe::App for AkinoApp<E> {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
