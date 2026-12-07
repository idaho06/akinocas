//! The application window and its egui UI (architecture.md §4.6; ADR 0016, 0017, 0026 §5): the
//! entry list, the author line (P2.8) and the status line (P2.9). The egui-free logic lives in
//! `acas-commands` (`AppState` + `update()`) and `acas-keys` (`KeyMachine`): this frame's egui
//! events go through the key machine, the commands it recognises through `update()`, and the
//! engine jobs the effects ask for to the engine host, which runs them on their own thread
//! (P6.7b; ADR 0026 §3, ADR 0027 §2).

use std::marker::PhantomData;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use acas_commands::export::PlotFormat;
use acas_commands::{Action, AppState, FilePurpose, FormField, Menu, Mode, Preferences, Registry};
use acas_engine::{Engine, EngineRequest, ProcessRunner, WorkerCommand};
use acas_expr::parser::parse_input;
use acas_expr::{Expr, Path};
use acas_keys::{KeyEvent, KeyMachine, KeyMap, KeyOutcome};
use acas_render::{DisplayList, LoadedFont, MathFont, RenderError};
use acas_session::{Entry, Session};
use acas_symplex::SymplexEngine;
use eframe::egui;
use egui::text::{CCursor, CCursorRange};

use crate::author::{ErrorMark, Preview, is_accept_command};
use crate::engine_host::{EngineFactory, EngineHost};
use crate::entries::{EntryRows, ScrolledTo};
use crate::form::{Form, field_id, is_choice};
use crate::layout_cache::LayoutCache;
use crate::menu::MenuBar;
use crate::paint::{AtlasTextures, FormulaBox, PaintColors, paint_list};
use crate::plot::PlotPane;
use crate::whichkey::WhichKey;

/// The id source of the author line's text field (`egui::Id::unique(AUTHOR_ID)`).
pub const AUTHOR_ID: &str = "author";

/// The egui id of the author line's text field.
pub(crate) fn author_id() -> egui::Id {
    egui::Id::unique(AUTHOR_ID)
}

/// The em size formulas are typeset at in the UI (the preview and the entry list) at zoom
/// step 0 when the preferences say nothing else: the default of the preferences'
/// `math_size` (P8.2b).
const FORMULA_SIZE: f32 = 22.0;

/// How soon the next frame is asked for while an engine job runs (P6.7b): only so the status
/// line's running time keeps counting in tenths of a second — the job's reply itself wakes the
/// UI through the host's waker ([`EngineHost::set_waker`]).
const REPAINT_WHILE_BUSY: Duration = Duration::from_millis(100);

/// The AkinoCAS window, over a computer algebra engine (symplex by default; tests use
/// `acas_engine::FakeEngine`). The engine itself lives on the host's background thread.
pub struct AkinoApp<E: Engine + 'static = SymplexEngine> {
    font: LoadedFont,
    glyphs: AtlasTextures,
    /// The egui-free app state (acas-commands): the session, the mode, the highlight, the
    /// author line's text and the status-line message.
    pub(crate) state: AppState,
    /// The command registry: the status line's display names and the default key sequences.
    pub(crate) registry: Registry,
    /// The key map built from the registry's default key sequences.
    pub(crate) keymap: KeyMap,
    /// The menu bar's data (P6.4 loop c1; ADR 0027 §4, §9), built once in [`Self::build`] —
    /// the registry never changes after it — and cloned (an `Rc`) into each frame's keyboard
    /// layer and menu bar.
    menus: Rc<[Menu]>,
    /// The transient key state (acas-keys): the pending prefix, the text swallow, Alt alone.
    machine: KeyMachine,
    /// The entry list's scroll memory: the highlight and the selected part it last scrolled
    /// to, so they scroll only when they change and the mouse wheel stays free otherwise.
    scrolled_to: ScrolledTo,
    /// The layout cache (P6.9): every entry's formula laid out at most once per selection, plus
    /// the counter [`Self::layouts`] reports.
    cache: LayoutCache,
    /// The author preview's cached state (P6.9): the last preview, keyed by the author text,
    /// the session's entry count and the math size.
    preview: Option<Preview>,
    /// The author line's error mark (P6.8): the failed accept's text and error span, underlined
    /// while the author text is unchanged; `None` while typing or when the line parses.
    error_mark: Option<ErrorMark>,
    /// The entry list's cached label metrics (P6.9), for the row heights.
    rows: EntryRows,
    /// The engine host (P6.7b): runs engine jobs on their own thread, started lazily with the
    /// first job; its replies are drained at the start of every frame and it records every
    /// request sent, timing every job for the status line's time part.
    host: EngineHost,
    /// The which-key popup's state (P6.6; interaction.md §6; ADR 0027 §19): when the pending
    /// prefix started, recomputed every frame after the keyboard is handled.
    whichkey: WhichKey,
    /// The form panel's state (P6.2c; ADR 0027 §5, §19): the last (command, focused field)
    /// seen, for the focus and the whole-text selection of a newly focused field.
    form: Form,
    /// The menu bar's state (P6.4 loop c1; ADR 0027 §4, §9; spike S5 K1/K2): the per-menu ids
    /// recorded while drawing, the menu to open on the next draw, the focus requests —
    /// see [`crate::menu`].
    pub(crate) menu: MenuBar,
    /// The plot pane's app-side state (implementation-plan P7.10; ADR 0028 §14): the data rect as
    /// last drawn and the sample cache with its counter — see [`crate::plot`].
    plot: PlotPane,
    /// The config directory (implementation-plan P8.2b; ADR 0029 §8, §9, §12): read at start-up
    /// by [`Self::with_config`], and where `SaveRecent` writes `recent.toml`; `None` keeps
    /// nothing.
    config: crate::config::ConfigDir,
    /// The file chooser (implementation-plan P8.1d; ADR 0029 §1): started for each
    /// `AppEffect::ChooseFile`; without one every dialog is answered as cancelled.
    chooser: Option<Box<dyn crate::files::FileChooser>>,
    /// The purpose of the file dialog currently open, if any (P8.1d): while one is open a
    /// second `ChooseFile` is ignored.
    dialog: Option<FilePurpose>,
    /// The screenshot slot of a pending plot shot (implementation-plan P8.4b, P8.5; ADR 0029
    /// §13–§14): [`Self::request_shot`]'s `request_screenshot` callback stores the image here;
    /// the next frame's [`Self::show`] takes it and finishes the shot.
    shot: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    /// What the pending screenshot is for — a PNG export to a path, or the clipboard; `None`
    /// while no shot is pending, and while one is pending a second request is ignored.
    shot_for: Option<ShotTarget>,
    /// Whether the app asked the window to close (File ▸ Quit, or the close button once the
    /// unsaved changes are settled; P8.1d).
    quitting: bool,
    /// The window title last sent to the window (ADR 0029 §7), so it is sent only when it
    /// changes.
    sent_title: Option<String>,
    /// The em size the math is typeset at at zoom step 0 (the preferences' `math_size`,
    /// [`FORMULA_SIZE`] by default; P8.2b) — the base of [`Self::math_size`].
    math_base: f32,
    /// Keeps the app tied to its engine type; the host itself is not generic.
    engine: PhantomData<E>,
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
    /// [`crate::worker::command`] — but only with the first engine command (P6.7b, Phase 4
    /// follow-up 3): the window opens without waiting for a worker. See
    /// [`AkinoApp::with_worker_command`].
    pub fn with_worker() -> Result<Self, RenderError> {
        match crate::worker::command() {
            Ok(cmd) => Self::with_worker_command(cmd),
            Err(e) => {
                let reason = format!("cannot find the app executable: {e}");
                Self::build(Box::new(move || Err(reason.clone())))
            }
        }
    }

    /// A new app whose engine is a worker started with `cmd` on the first engine command: no
    /// process is started while the window opens, and the app opens with no status message. A
    /// worker that cannot start shows at the first engine command as
    /// `Simplify(#1): engine not available: <reason>`. Fails only if a bundled font cannot be
    /// loaded.
    pub fn with_worker_command(cmd: WorkerCommand) -> Result<Self, RenderError> {
        Self::build(Box::new(move || {
            ProcessRunner::new(cmd.clone()).map_err(|e| e.to_string())
        }))
    }
}

impl<E: Engine + 'static> AkinoApp<E> {
    /// A new app over `engine`, whose host hands it over on the first engine request (P6.7b),
    /// with the default math font and an empty session. Fails only if a bundled font cannot be
    /// loaded.
    pub fn with_engine(engine: E) -> Result<Self, RenderError> {
        let mut slot = Some(engine);
        Self::build(Box::new(move || {
            slot.take()
                .ok_or_else(|| "the engine was already handed over".to_owned())
        }))
    }

    /// Builds the app around an engine made lazily by `factory` — called on the first engine
    /// request, on the host's thread — with the default math font, an empty session, the
    /// built-in command registry restricted to symplex's capabilities (ADR 0027 §15: static,
    /// independent of the lazy worker), its default key map and the menu bar's data built from
    /// it once. Fails only if a bundled font cannot be loaded.
    fn build(factory: EngineFactory<E>) -> Result<Self, RenderError> {
        let registry = Registry::builtin().restricted_to(&SymplexEngine::new().capabilities());
        let keymap = KeyMap::defaults(&registry);
        let menus: Rc<[Menu]> = registry.menus().into();
        Ok(Self {
            font: LoadedFont::new(MathFont::default())?,
            glyphs: AtlasTextures::default(),
            state: AppState::new(),
            registry,
            keymap,
            menus,
            machine: KeyMachine::new(),
            scrolled_to: ScrolledTo::new(),
            cache: LayoutCache::new(),
            preview: None,
            error_mark: None,
            rows: EntryRows::new(),
            host: EngineHost::new(factory),
            whichkey: WhichKey::new(),
            form: Form::new(),
            menu: MenuBar::new(),
            plot: PlotPane::new(),
            config: crate::config::ConfigDir::none(),
            chooser: None,
            dialog: None,
            shot: Arc::new(Mutex::new(None)),
            shot_for: None,
            quitting: false,
            sent_title: None,
            math_base: FORMULA_SIZE,
            engine: PhantomData,
        })
    }

    /// The app with its config directory (implementation-plan P8.2b; ADR 0029 §9, §12): the
    /// preferences, the key map and the recent files are read from it, the session starts with
    /// the preferred settings, the math font and size follow the preferences, and every issue
    /// found shows in the status line, joined by `; `. `SaveRecent` writes its `recent.toml`.
    pub fn with_config(mut self, config: crate::config::ConfigDir) -> Self {
        let (prefs, mut issues) = config.load_preferences();
        let (keymap, keymap_issues) = config.load_keymap(&self.registry);
        issues.extend(keymap_issues);
        self.state.prefs = prefs.clone();
        self.state.session = prefs.new_session();
        self.state.saved_revision = self.state.session.revision();
        self.state.recent = config.load_recent();
        self.keymap = keymap;
        self.apply_appearance(&prefs, &mut issues);
        if !issues.is_empty() {
            self.state.error(issues.join("; "));
        }
        self.config = config;
        self
    }

    /// Applies the preferences' appearance — the math font and the math size (implementation-plan
    /// P8.2b, P8.2c; ADR 0029 §9): the font switches through [`MathFont::by_name`] and
    /// [`LoadedFont::new`] — an unknown name keeps the current font, and a load failure adds the
    /// issue `preferences: math_font: <error>` to `issues` — and the layout cache and the author
    /// preview start over when the font changes, since they assume the font never changes; the
    /// math size becomes the base of [`Self::math_size`].
    fn apply_appearance(&mut self, prefs: &Preferences, issues: &mut Vec<String>) {
        if let Some(font) = MathFont::by_name(&prefs.math_font) {
            match LoadedFont::new(font) {
                Ok(loaded) => {
                    // The layout cache and the author preview assume the font never changes:
                    // start them over when the new font is not the current one.
                    if loaded.font().name != self.font.font().name {
                        self.cache = LayoutCache::new();
                        self.preview = None;
                    }
                    self.font = loaded;
                }
                Err(error) => issues.push(format!("preferences: math_font: {error}")),
            }
        }
        self.math_base = prefs.math_size as f32;
    }

    /// The app with this file chooser (implementation-plan P8.1d); without one, every dialog
    /// is answered as cancelled.
    pub fn with_chooser(mut self, chooser: impl crate::files::FileChooser + 'static) -> Self {
        self.chooser = Some(Box::new(chooser));
        self
    }

    /// Draws the whole window into `ui`, after draining the engine host's replies and running
    /// the key machine on this frame's events.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Let the engine thread wake this context when it sends a reply, so the answer shows
        // without any input (P6.7b); cloning the context is cheap, so repeat it every frame.
        self.host.set_waker(ctx.clone());
        self.collect_replies(&ctx);
        // The open file dialog's answer, if the chooser has one this frame (P8.1d): it goes
        // back to `update()` as `FileChosen` with the request's purpose, and the dialog is free
        // again for the next request.
        let dialog_answer = match self.dialog {
            Some(purpose) => self
                .chooser
                .as_mut()
                .and_then(|chooser| chooser.poll().map(|answer| (purpose, answer))),
            None => None,
        };
        if let Some((purpose, answer)) = dialog_answer {
            self.dialog = None;
            self.dispatch(&ctx, Action::FileChosen(purpose, answer));
        }
        // The pending plot screenshot (implementation-plan P8.4b, P8.5; ADR 0029 §13–§14): once
        // egui has delivered it, the shot has a target and the pane's rect is known, crop the
        // image to the pane and finish the shot — encode it as a PNG and write it, answering
        // `FileWritten`/`FileFailed` (purpose `ExportPlot`), or put it on the clipboard.
        if self.shot_for.is_some()
            && lock(&self.shot).is_some()
            && let Some(rect) = self.plot.frame()
        {
            let (image, target) = (lock(&self.shot).take(), self.shot_for.take());
            if let (Some(image), Some(target)) = (image, target) {
                let ppp = ctx.pixels_per_point();
                match target {
                    ShotTarget::Png(path) => {
                        let answer = match crate::export::png_of(&image, rect, ppp) {
                            Ok(bytes) => match acas_session::write_atomic(&path, &bytes) {
                                Ok(()) => Action::FileWritten(FilePurpose::ExportPlot, path),
                                Err(error) => Action::FileFailed(
                                    FilePurpose::ExportPlot,
                                    path,
                                    error.to_string(),
                                ),
                            },
                            Err(error) => Action::FileFailed(FilePurpose::ExportPlot, path, error),
                        };
                        self.dispatch(&ctx, answer);
                    }
                    ShotTarget::Clipboard => {
                        ctx.copy_image(image.region(&rect, Some(ppp)));
                        self.state.info("Copied the plot");
                    }
                }
            }
        }
        // The window's close button (ADR 0029 §11): the close is cancelled here and routed
        // through `CloseRequested`, so the unsaved form can settle it first; once the app is
        // quitting, the close goes through.
        if !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dispatch(&ctx, Action::CloseRequested);
        }
        // The window title follows the state (ADR 0029 §7); it is sent only when it changes.
        let title = self.state.title();
        if self.sent_title.as_ref() != Some(&title) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.sent_title = Some(title);
        }
        // The menu bar's data, built once in `build`, shared by the keyboard layer and the bar
        // itself (the registry is static, so it cannot change mid-frame).
        let menus = self.menus.clone();
        self.keyboard(&ctx, &menus);
        // A focus request left by the menu layer (the first item of a menu opened from the
        // keyboard, a submenu button after Esc): applied before any widget, as the author
        // line's and a form field's are.
        if let Some(id) = self.menu.focus_request.take() {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        // The which-key popup's state follows the key machine's pending prefix (P6.6;
        // interaction.md §6; ADR 0027 §19): no prefix, none pending; a new or changed prefix,
        // started now.
        self.whichkey.update(self.machine.pending(), ctx.time());
        if self.state.busy() {
            // The engine works on its own thread: only the status line's running time changes
            // on its own, so a slow repaint is enough — the reply itself wakes the UI through
            // the host's waker (P6.7b).
            ctx.request_repaint_after(REPAINT_WHILE_BUSY);
        }
        self.focus_author(&ctx);
        self.form.focus(&self.state, &ctx);
        // The command palette's query field (implementation-plan P6.5 loop c; ADR 0027 §9,
        // §16): in Palette mode it holds the focus, like the author line's and a form
        // field's.
        crate::palette::focus(&self.state, &ctx);
        // The menu bar (P6.4 loop c1; ADR 0027 §4, §9; interaction.md §4; spike S5 K1/K2):
        // declared first, as the window's top panel.
        let menu_panel = egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui, &menus));
        let status = self.state.status_line(&self.registry);
        let time = self.host.time_text();
        let math_size = self.math_size();
        let mut painter =
            FormulaPainter::new(&self.font, &mut self.glyphs, &mut self.cache, math_size);
        // Declared before the author panel so the status line is the lowest panel.
        let status_panel = egui::Panel::bottom("status")
            .show(ui, |ui| crate::status::show(&status, time.as_deref(), ui));
        egui::Panel::bottom("author").show(ui, |ui| {
            crate::author::show(
                &mut self.state.author,
                &self.state.session,
                &mut self.preview,
                &mut self.error_mark,
                &mut painter,
                ui,
            )
        });
        // The form panel (P6.2c; ADR 0027 §19): declared after the author panel, so it sits
        // just above the author line — a bottom panel, not a popup or a modal. Its edits are
        // collected while drawing and dispatched after the panels, so the state is not
        // mutated while they borrow it.
        let form_actions = if self.state.form.is_some() {
            egui::Panel::bottom("form")
                .show(ui, |ui| self.form.show(&self.state, &self.registry, ui))
                .inner
        } else {
            Vec::new()
        };
        // The plot pane (implementation-plan P7.10; ADR 0028 §3, §14; spike S7): declared before
        // the CentralPanel, so the entry list takes what is left — right of it when the pane is
        // Beside, below it when Under, nothing when Hidden. Its actions (the pane's size and the
        // mouse's) are collected while drawing and dispatched after the panels, as the form
        // panel's are, so the state is not mutated while they borrow it.
        let plot_actions = crate::plot::show(&self.state, &mut self.plot, ui);
        egui::CentralPanel::default().show(ui, |ui| {
            crate::entries::show(
                &self.state,
                &mut self.scrolled_to,
                &mut self.rows,
                &mut painter,
                ui,
            )
        });
        for action in plot_actions {
            self.dispatch(&ctx, action);
        }
        for action in form_actions {
            self.dispatch(&ctx, action);
        }
        // The which-key popup floats above everything, just above the status line (P6.6;
        // ADR 0027 §19).
        self.whichkey.show(
            &ctx,
            &self.keymap,
            &self.registry,
            self.state.mode,
            status_panel.response.rect.height(),
        );
        // The command palette (implementation-plan P6.5 loop c; ADR 0027 §9, §16;
        // interaction.md §2): a floating area drawn last, so it floats above everything,
        // anchored top-centre just below the menu bar. Its edits are collected while
        // drawing and dispatched after, so the state is not mutated while it is drawn (as
        // the form panel's are, P6.2c).
        let palette_actions = crate::palette::show(
            &self.state,
            &self.registry,
            &self.keymap,
            &ctx,
            menu_panel.response.rect.height(),
        );
        for action in palette_actions {
            self.dispatch(&ctx, action);
        }
        // The menu bar's mode/popup sync (P6.4 loop c1; ADR 0027 §9): a popup open while the
        // mode is not Menu enters Menu mode; Menu mode with no popup open leaves it.
        self.menu_after_draw(&ctx);
    }

    /// The key adapter, before any widget: the menu layer takes its keys first
    /// ([`crate::menu`]), then each of the remaining events goes to the key machine through
    /// [`Self::feed_key`], and the events it passes go back to egui. Afterwards, outside
    /// Author and Menu mode (Form included), the focus move egui derived from Tab/arrows in
    /// its begin pass is cancelled, so no key moves the focus — in Menu mode egui's own
    /// ↑/↓ navigation needs it.
    fn keyboard(&mut self, ctx: &egui::Context, menus: &[Menu]) {
        let events = ctx.input_mut(|i| std::mem::take(&mut i.events));
        let mut kept = Vec::with_capacity(events.len());
        let events = self.menu_keyboard(ctx, events, menus);
        for event in events {
            match crate::input::key_event(&event) {
                Some(key_event) => self.feed_key(ctx, event, key_event, &mut kept),
                None => kept.push(event),
            }
        }
        ctx.input_mut(|i| i.events = kept);
        // The focus move egui derived from Tab/arrows in its begin pass is cancelled in every
        // mode but Author and Menu (Form included, so egui's own Tab walk never fights the
        // form's field focus; Menu excluded, so egui's ↑/↓ walk the open menu), so no key
        // moves the focus.
        if !matches!(self.state.mode, Mode::Author | Mode::Menu) {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
    }

    /// Feeds one of the frame's events to the key machine with the mode current at that point
    /// (a command may change it mid-frame) — a command runs through [`Self::dispatch`], a pending
    /// prefix or a consumed event is dropped, and a passed event goes back to egui (`kept`). In
    /// Form mode, a passed text on a choice field (which has no text widget to take it) is
    /// dispatched as `Action::FormEdit` of the focused field instead — a choice letter picks the
    /// option and moves on (ADR 0027 §7; interaction.md §5).
    fn feed_key(
        &mut self,
        ctx: &egui::Context,
        event: egui::Event,
        key_event: KeyEvent,
        kept: &mut Vec<egui::Event>,
    ) {
        let mode = self.state.mode;
        match self.machine.feed(mode, &self.keymap, &key_event) {
            KeyOutcome::Command(id) => {
                self.dispatch(ctx, Action::Run(id));
            }
            KeyOutcome::Pending | KeyOutcome::Consumed => {}
            KeyOutcome::Pass => {
                if mode == Mode::Form
                    && let egui::Event::Text(text) = &event
                    && let Some((focus, field)) = self.focused_field()
                    && is_choice(&field.kind)
                {
                    self.dispatch(ctx, Action::FormEdit(focus, text.clone()));
                } else if mode == Mode::Form
                    && let Some(step) = arrow_step(&event)
                    && let Some((focus, field)) = self.focused_field()
                    && let Some(label) = crate::form::stepped_option(field, step)
                {
                    // P8.1e (the owner's P8.1d live check): `←`/`→` step through the focused
                    // choice's options, wrapping; a pick by label keeps the focus.
                    self.dispatch(ctx, Action::FormEdit(focus, label));
                } else {
                    kept.push(event);
                }
            }
        }
    }

    /// The open form's focused field and its index, when a form is open and the index is in
    /// range.
    fn focused_field(&self) -> Option<(usize, &FormField)> {
        let form = self.state.form.as_ref()?;
        Some((form.focus, form.fields.get(form.focus)?))
    }

    /// Applies `action` to the state with `update()` and runs the effects it returns — the engine
    /// jobs through the host, on the engine's own thread (P6.7b; ADR 0026 §3), the file writes
    /// and reads in the runtime (P8.1d) — and runs the effects the runtime leaves to the app:
    /// every [`acas_commands::Effect::InsertText`] it produced is inserted at the caret (F3/F4;
    /// see [`Self::insert_text`]), [`acas_commands::Effect::CopyText`] goes to the clipboard
    /// (Edit ▸ Copy as text / LaTeX), [`acas_commands::Effect::Quit`] closes the window
    /// (File ▸ Quit), [`acas_commands::Effect::ChooseFile`] starts the chooser's dialog (or is
    /// answered as cancelled when there is no chooser), and
    /// [`acas_commands::Effect::SaveRecent`] writes `recent.toml` in the config directory
    /// (implementation-plan P6.4, P8.1d; ADR 0027 §4, ADR 0029 §1, §8; interaction.md §4), and
    /// [`acas_commands::Effect::SavePreferences`] applies the math font and size at once and
    /// writes `preferences.toml` (implementation-plan P8.2c; ADR 0029 §9), and
    /// [`acas_commands::Effect::ExportPlot`] / [`acas_commands::Effect::CopyPlotImage`] write the
    /// plot's picture: the SVG is built from the pane's curves and written at once, answered with
    /// `FileWritten`/`FileFailed` (purpose `ExportPlot`), while the PNG export and the clipboard
    /// copy need a screenshot, so they start one ([`Self::request_shot`]) and are finished on a
    /// later frame in [`Self::show`] (implementation-plan P8.4b, P8.5; ADR 0029 §13–§14). An
    /// accept of the author line that fails to parse is marked, so the line shows the error
    /// (P6.8; see [`Self::mark_parse_error`]).
    pub(crate) fn dispatch(&mut self, ctx: &egui::Context, action: Action) {
        // P6.8: whether this is an accept of the author line, noted before the action is moved.
        let accept = matches!(&action, Action::Run(id) if is_accept_command(id));
        let effects =
            crate::runtime::dispatch(&mut self.state, &self.registry, &mut self.host, action);
        if accept {
            self.mark_parse_error(ctx);
        }
        // The dialogs answered as cancelled at once, because there is no chooser, and the plot
        // files written at once (the SVG export): dispatched after the effect loop, so the
        // answer does not recurse into this dispatch.
        let mut cancelled = Vec::new();
        let mut file_answers = Vec::new();
        for effect in effects {
            match effect {
                crate::runtime::AppEffect::InsertText(text) => self.insert_text(ctx, &text),
                // Edit ▸ Copy as text / LaTeX (P6.4; ADR 0027 §4): the clipboard is the app's.
                crate::runtime::AppEffect::CopyText(text) => ctx.copy_text(text),
                // File ▸ Quit (P6.4; ADR 0027 §4): close the app window.
                crate::runtime::AppEffect::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                }
                // P8.1d: start the chooser's dialog for the request; while a dialog is open a
                // second request is ignored, and with no chooser the dialog is cancelled.
                crate::runtime::AppEffect::ChooseFile(request) => {
                    if self.dialog.is_none() {
                        if let Some(chooser) = self.chooser.as_mut() {
                            chooser.start(&request, ctx);
                            self.dialog = Some(request.purpose);
                        } else {
                            cancelled.push(request);
                        }
                    }
                }
                // P8.2b: store the recent-file list in the config directory.
                crate::runtime::AppEffect::SaveRecent(recent) => {
                    if let Err(error) = self.config.save_recent(&recent) {
                        self.state.error(format!("recent files: {error}"));
                    }
                }
                // P8.2c: apply the new math font and size at once, then write
                // `preferences.toml`; a failed write shows on the status line
                // (`preferences: …`) but the appearance stays applied.
                crate::runtime::AppEffect::SavePreferences(prefs) => {
                    let mut issues = Vec::new();
                    self.apply_appearance(&prefs, &mut issues);
                    if let Err(error) = self.config.save_preferences(&prefs) {
                        issues.push(format!("preferences: {error}"));
                    }
                    if !issues.is_empty() {
                        self.state.error(issues.join("; "));
                    }
                }
                // P8.4b, P8.5 (ADR 0029 §13–§14): the plot's pictures are the app's — a
                // screenshot needs a real window. The SVG is built from the pane's curves and
                // written at once; the PNG and the clipboard copy start a screenshot, finished
                // on a later frame in `show`.
                crate::runtime::AppEffect::ExportPlot { path, format } => match format {
                    PlotFormat::Svg => {
                        let svg = crate::plot::svg_of(&self.state, &mut self.plot);
                        let answer = match acas_session::write_atomic(&path, svg.as_bytes()) {
                            Ok(()) => Action::FileWritten(FilePurpose::ExportPlot, path),
                            Err(error) => {
                                Action::FileFailed(FilePurpose::ExportPlot, path, error.to_string())
                            }
                        };
                        file_answers.push(answer);
                    }
                    PlotFormat::Png => self.request_shot(ctx, ShotTarget::Png(path)),
                },
                crate::runtime::AppEffect::CopyPlotImage => {
                    self.request_shot(ctx, ShotTarget::Clipboard)
                }
            }
        }
        for answer in file_answers {
            self.dispatch(ctx, answer);
        }
        for request in cancelled {
            self.dispatch(ctx, Action::FileChosen(request.purpose, None));
        }
    }

    /// Starts a plot screenshot for `target` (P8.4b PNG export, P8.5 Copy plot as image;
    /// ADR 0029 §13–§14): asks egui for a screenshot of the window — the callback stores the
    /// image in [`Self::shot`] and asks for a repaint, so the next frame's [`Self::show`]
    /// finishes the shot. While a shot is pending a second request is ignored.
    fn request_shot(&mut self, ctx: &egui::Context, target: ShotTarget) {
        if self.shot_for.is_some() {
            return;
        }
        self.shot_for = Some(target);
        let slot = Arc::clone(&self.shot);
        let repaint = ctx.clone();
        ctx.request_screenshot(move |image| {
            *lock(&slot) = Some(image);
            repaint.request_repaint();
        });
        ctx.request_repaint();
    }

    /// P6.8 error display: when an accept of the author line (`author.accept` /
    /// `author.accept_simplify`) leaves the app in Author mode with the line unchanged because
    /// it does not parse, put the caret at the error's span start — as Derive put the cursor
    /// where the error was — through the text edit's stored state, and remember the failed text
    /// and its error span, so [`crate::author::show`] underlines the span while the text is
    /// unchanged. A line that parses (accepted, or a trailing-`=` guess refused while a job
    /// runs, ADR 0027 §2) and a blank line mark nothing.
    fn mark_parse_error(&mut self, ctx: &egui::Context) {
        if self.state.mode != Mode::Author || self.state.author.trim().is_empty() {
            return;
        }
        // The line is parsed borrowed; its text is cloned only for the mark, i.e. when it fails.
        let Err(error) = parse_input(&self.state.author, &self.state.session.parse_context())
        else {
            return;
        };
        let mark = ErrorMark::new(self.state.author.clone(), error.span);
        crate::form::set_caret(
            ctx,
            author_id(),
            CCursorRange::one(CCursor::new(mark.span.start)),
        );
        self.error_mark = Some(mark);
    }

    /// Inserts `text` at the caret of the text widget that owns the keyboard in this mode — the
    /// focused form field's edit (Form mode) or the author line (Author mode); F3/F4
    /// (`Effect::InsertText`; interaction.md §5): the widget owns the caret, so the text goes in
    /// through its state ([`crate::form::insert_at_caret`]) and the result is dispatched as a
    /// `FormEdit` of the focused field, or written to `state.author`. Does nothing in the other
    /// modes, when no form is open, or when the focused field is a choice (it has no text
    /// widget).
    fn insert_text(&mut self, ctx: &egui::Context, text: &str) {
        // The widget that takes the text: its id, its current text, and — for a form field —
        // the field's index (`None` for the author line).
        let (id, current, field) = match self.state.mode {
            Mode::Form => match self.focused_field() {
                Some((focus, field)) if !is_choice(&field.kind) => {
                    (field_id(focus), field.text.as_str(), Some(focus))
                }
                _ => return,
            },
            Mode::Author => (author_id(), self.state.author.as_str(), None),
            _ => return,
        };
        let new_text = crate::form::insert_at_caret(ctx, id, current, text);
        match field {
            Some(focus) => self.dispatch(ctx, Action::FormEdit(focus, new_text)),
            None => self.state.author = new_text,
        }
    }

    /// Drains every reply the engine host has sent so far — each timed on the host's clock as
    /// it is collected — and feeds each into the dispatch (P6.7b): a job's answer becomes
    /// [`Action::EngineDone`], a failed engine start [`Action::EngineUnavailable`].
    fn collect_replies(&mut self, ctx: &egui::Context) {
        for reply in self.host.take_replies() {
            let action = match reply.result {
                Ok(response) => Action::EngineDone(reply.job, response),
                Err(reason) => Action::EngineUnavailable(reply.job, reason),
            };
            self.dispatch(ctx, action);
        }
    }

    /// The focus of the author line (S5 #7): in Author mode the line holds the keyboard
    /// focus; in any other mode its focus is surrendered.
    fn focus_author(&self, ctx: &egui::Context) {
        crate::form::hold_focus(ctx, author_id(), self.state.mode == Mode::Author);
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

    /// Every engine request the app has sent, in order (P6.7b; for tests: the engine itself
    /// lives on its own thread).
    pub fn requests(&self) -> &[EngineRequest] {
        self.host.requests()
    }

    /// The glyph atlas and its textures.
    pub fn glyphs(&self) -> &AtlasTextures {
        &self.glyphs
    }

    /// The session's file, if it was saved or opened (P8.1d; for tests).
    pub fn file(&self) -> Option<&std::path::Path> {
        self.state.file.as_deref()
    }

    /// The recent files, newest first (P8.1d; for tests).
    pub fn recent(&self) -> &[std::path::PathBuf] {
        &self.state.recent
    }

    /// The window title the app keeps on the window (ADR 0029 §7).
    pub fn title(&self) -> String {
        self.state.title()
    }

    /// Whether the app asked the window to close (File ▸ Quit, or the close button once the
    /// unsaved changes are settled; P8.1d; for tests).
    pub fn quitting(&self) -> bool {
        self.quitting
    }

    /// The preferences in use (P8.2b; for tests).
    pub fn prefs(&self) -> &acas_commands::Preferences {
        &self.state.prefs
    }

    /// The math font's name (P8.2b; for tests).
    pub fn math_font(&self) -> &str {
        self.font.font().name
    }

    /// The math size in points at the current zoom step (P8.2b; P6.4 loop c3): the base size
    /// (the preferences' `math_size`, [`FORMULA_SIZE`] by default) scaled by 1.1 per step.
    pub fn math_size(&self) -> f32 {
        self.math_base * 1.1_f32.powi(self.state.zoom)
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

    /// The open command form, if any (for tests; ADR 0027 §5) — the panel draws it, and in
    /// Form mode its focused field takes the keyboard.
    pub fn form(&self) -> Option<&acas_commands::FormState> {
        self.state.form.as_ref()
    }

    /// The open command palette, if any (for tests; implementation-plan P6.5 loop b;
    /// ADR 0027 §9, §16) — the panel draws it, and in Palette mode its query field takes
    /// the keyboard.
    pub fn palette(&self) -> Option<&acas_commands::PaletteState> {
        self.state.palette.as_ref()
    }

    /// The status line's text: the pending message (an engine error) if there is one, else the
    /// highlighted entry's origin — `typed`, or `Simplify(#n)` (interaction.md §1).
    pub fn status_text(&self) -> String {
        self.state.status_text(&self.registry)
    }
    /// The plot pane's interaction state: the cross, the pane's size in pixels, trace and the
    /// current curve (implementation-plan P7.9 loop b; for tests).
    pub fn plot_state(&self) -> &acas_commands::PlotState {
        &self.state.plot
    }

    /// The plot pane's data area (the frame inside the axes) in screen points, as last drawn;
    /// `None` while the pane is hidden (implementation-plan P7.10; ADR 0028 §11; for tests).
    pub fn plot_rect(&self) -> Option<egui::Rect> {
        self.plot.frame()
    }

    /// How many times a curve was sampled since the app started: a repaint that changes neither
    /// the curves, the view nor the pane's size samples none (implementation-plan P7.10, as
    /// [`Self::layouts`] for P6.9).
    pub fn samples(&self) -> u64 {
        self.plot.samples()
    }
}

/// The typesetting kit the views paint formulas with: the loaded font, the glyph atlas with
/// its textures, the layout cache the formulas are laid out into once, and the em size they
/// are typeset at (the zoom step's, [`AkinoApp::math_size`]).
pub(crate) struct FormulaPainter<'a> {
    font: &'a LoadedFont,
    glyphs: &'a mut AtlasTextures,
    cache: &'a mut LayoutCache,
    /// The em size the formulas are typeset at.
    size: f32,
}

impl<'a> FormulaPainter<'a> {
    /// A painter over the app's `font`, `glyphs` and layout `cache`, typesetting at em `size`.
    fn new(
        font: &'a LoadedFont,
        glyphs: &'a mut AtlasTextures,
        cache: &'a mut LayoutCache,
        size: f32,
    ) -> Self {
        Self {
            font,
            glyphs,
            cache,
            size,
        }
    }

    /// The em size this painter typesets formulas at, as bits (f32 is not `Eq`) — the size part
    /// of the cache keys (the zoom step's, [`AkinoApp::math_size`]).
    pub(crate) fn size_bits(&self) -> u32 {
        self.size.to_bits()
    }

    /// The cached laid-out form of `entry`'s formula at `selection` (`None` = no selection, a
    /// root path = the whole entry): laid out at this painter's size and counted on the first
    /// use of the key, cached after; `None` for a comment or a failed layout — the failure is
    /// cached too, so it is not retried on every frame (P6.9).
    pub(crate) fn entry_list(
        &mut self,
        entry: &Entry,
        selection: Option<&Path>,
    ) -> Option<Arc<DisplayList>> {
        self.cache
            .entry_list(entry, selection, self.font, self.size)
    }

    /// Lays out `expr` at this painter's size now — the author preview — counting it in the
    /// cache; `None` when the layout fails.
    pub(crate) fn layout_preview(&mut self, expr: &Expr) -> Option<Arc<DisplayList>> {
        self.cache.layout(expr, None, self.font, self.size)
    }

    /// Paints `list` inline at the cursor in `colors`, sized and placed by its effective box
    /// `fm` (see [`Self::formula_box`]): a `(fm.width, fm.ascent + fm.descent)` hover-sensing
    /// painter, its baseline-left corner at the allocated rect's left top plus the ascent — so
    /// a tall formula is allocated (and placed) by the glyphs it actually draws. Returns that
    /// origin (the baseline-left corner in screen coordinates).
    pub(crate) fn paint_list_inline(
        &mut self,
        ui: &mut egui::Ui,
        list: &DisplayList,
        fm: FormulaBox,
        colors: PaintColors,
    ) -> egui::Pos2 {
        let (response, painter) = ui.allocate_painter(
            egui::vec2(fm.width, fm.ascent + fm.descent),
            egui::Sense::hover(),
        );
        let origin = response.rect.left_top() + egui::vec2(0.0, fm.ascent);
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

    /// The laid-out formula's effective box at `ppp` (see [`crate::paint::formula_box`]),
    /// measured through this painter's font and glyph atlas.
    pub(crate) fn formula_box(&mut self, list: &DisplayList, ppp: f32) -> FormulaBox {
        crate::paint::formula_box(self.glyphs, self.font.font(), list, ppp)
    }
}

impl<E: Engine + 'static> eframe::App for AkinoApp<E> {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// What a pending plot screenshot is for (implementation-plan P8.4b, P8.5; ADR 0029 §13–§14):
/// see [`AkinoApp::shot_for`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ShotTarget {
    /// Encode the cropped screenshot as a PNG and write it to this path, answering
    /// `Action::FileWritten`/`Action::FileFailed` with purpose `FilePurpose::ExportPlot`.
    Png(PathBuf),
    /// Put the cropped screenshot on the clipboard (`Context::copy_image`).
    Clipboard,
}

/// Locks `mutex`, treating a poisoned lock as unlocked: the screenshot slot is written from the
/// `request_screenshot` callback and read each frame, and neither cares about the other's
/// panic (as [`crate::files`]' `FakeChooser` does not either).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The step of a pressed `←` (−1) or `→` (+1) with no modifier, else `None` (P8.1e).
fn arrow_step(event: &egui::Event) -> Option<i32> {
    match event {
        egui::Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if modifiers.is_none() => match key {
            egui::Key::ArrowLeft => Some(-1),
            egui::Key::ArrowRight => Some(1),
            _ => None,
        },
        _ => None,
    }
}
