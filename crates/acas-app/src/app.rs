//! The application window and its egui UI: the entry list, the author line and the status
//! line. The egui-free logic lives in `acas-commands` (`AppState` + `update()`) and `acas-keys`
//! (`KeyMachine`): this frame's egui events go through the key machine, the commands it
//! recognises through `update()`, and the engine jobs the effects ask for to the engine host,
//! which runs them on their own thread.

use std::marker::PhantomData;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use acas_commands::export::PlotFormat;
use acas_commands::localize;
use acas_commands::{
    Action, AppState, CommandId, CopyFormat, DemoStatus, Effect, FilePurpose, FormField, Lang,
    McpReply, McpRequest, McpRequestKind, Menu, MessageKind, Mode, Preferences, Registry, ReplyTx,
    Theme,
};
use acas_engine::{Engine, EngineRequest, ProcessRunner, WorkerCommand};
use acas_expr::parser::parse_input;
use acas_expr::{Expr, NumberStyle, Path};
use acas_keys::{KeyEvent, KeyMachine, KeyMap, KeyOutcome};
use acas_render::{DisplayList, LoadedFont, MathFont, RenderError};
use acas_session::{Entry, Session, comment_line};
use acas_symplex::SymplexEngine;
use eframe::egui;
use egui::text::{CCursor, CCursorRange};

use crate::author::{ErrorMark, Preview, is_accept_command};
use crate::engine_host::{EngineFactory, EngineHost};
use crate::entries::{EntryRows, ScrolledTo};
use crate::form::{Form, field_id, is_choice};
use crate::help::HelpPane;
use crate::layout_cache::LayoutCache;
use crate::menu::MenuBar;
use crate::paint::{AtlasTextures, FormulaBox, PaintColors, paint_list};
use crate::plot::PlotPane;
use crate::runtime::{read_answer, write_answer};
use crate::whichkey::WhichKey;

/// The id source of the author line's text field (`egui::Id::unique(AUTHOR_ID)`).
pub const AUTHOR_ID: &str = "author";

/// The egui id of the author line's text field.
pub(crate) fn author_id() -> egui::Id {
    egui::Id::unique(AUTHOR_ID)
}

/// How soon the next frame is asked for while an engine job runs: only so the status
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
    /// The command registry, in the state's language ([`Self::refresh_menus`]): the default
    /// key sequences, the English names `update()`'s messages use and the titles the views show.
    pub(crate) registry: Registry,
    /// The key map built from the registry's default key sequences.
    pub(crate) keymap: KeyMap,
    /// The menu bar's data in the registry's language, rebuilt with it on a change of language or copy
    /// format, and cloned (an `Rc`) into each frame's keyboard layer and menu bar.
    menus: Rc<[Menu]>,
    /// The copy format the cached menus name.
    menus_format: CopyFormat,
    /// The transient key state (acas-keys): the pending prefix, the text swallow, Alt alone.
    machine: KeyMachine,
    /// Whether the action being dispatched is the key machine's own command (see
    /// [`Self::dispatch`]): any other mode change drops the machine's pending prefix.
    from_keys: bool,
    /// The entry list's scroll memory: the highlight and the selected part it last scrolled
    /// to, so they scroll only when they change and the mouse wheel stays free otherwise.
    scrolled_to: ScrolledTo,
    /// The palette's scroll memory:
    /// the chosen row the palette last scrolled into view, so it scrolls only when the
    /// selection changes and a mouse-wheel scroll of the list is not fought every frame.
    palette_scrolled: Option<usize>,
    /// The layout cache: every entry's formula laid out at most once per selection, plus its
    /// share of the counter [`Self::layouts`] reports.
    cache: LayoutCache,
    /// The layouts the replaced caches counted — a font change and a whole-session replacement
    /// each start a new cache — so [`Self::layouts`] counts since the app started.
    replaced_layouts: u64,
    /// The author preview's cached state: the last preview, keyed by the author text,
    /// the session's entry count and the math size.
    preview: Option<Preview>,
    /// The author line's error mark: the failed accept's text and error span, underlined
    /// while the author text is unchanged; `None` while typing or when the line parses.
    error_mark: Option<ErrorMark>,
    /// The entry list's cached label metrics, for the row heights.
    rows: EntryRows,
    /// The session's replacement count as the window was last drawn with: when it moves, the
    /// session was replaced whole and the formula caches start over, since entry ids are
    /// only unique within one replacement.
    seen_replacements: u64,
    /// The engine host: runs engine jobs on their own thread, started lazily with the
    /// first job; [`Self::poll`] drains its replies and it records every
    /// request sent, timing every job for the status line's time part.
    host: EngineHost,
    /// The which-key popup's state: when the pending
    /// prefix started, recomputed every frame after the keyboard is handled.
    whichkey: WhichKey,
    /// The form panel's state: the last (command, focused field)
    /// seen, for the focus and the whole-text selection of a newly focused field.
    form: Form,
    /// The menu bar's state: the per-menu ids
    /// recorded while drawing, the menu to open on the next draw, the focus requests —
    /// see [`crate::menu`].
    pub(crate) menu: MenuBar,
    /// The plot pane's app-side state: the data rect as
    /// last drawn and the sample cache with its counter — see [`crate::plot`].
    plot: PlotPane,
    /// The help pane's app-side state: the panel's
    /// rect and the scroll offset as last drawn, and the pending scroll steps — see
    /// [`crate::help`].
    help: HelpPane,
    /// The config directory: read at start-up
    /// by [`Self::with_config`], and where `SaveRecent` writes the recent-files file; `None`
    /// keeps nothing.
    config: crate::config::ConfigDir,
    /// The file chooser: started for each
    /// `AppEffect::ChooseFile`; without one every dialog is answered as cancelled.
    chooser: Option<Box<dyn crate::files::FileChooser>>,
    /// The purpose of the file dialog currently open, if any: while one is open a
    /// second `ChooseFile` is ignored.
    dialog: Option<FilePurpose>,
    /// The session file given on the command line, opened by the first [`Self::poll`]:
    /// `akinocas file.acas`, the `.acas` file association of the Windows installer.
    open_on_start: Option<PathBuf>,
    /// The welcome screen: while set, the entry list's central panel shows
    /// [`crate::welcome`] instead of the entries, until the first user action — a key, a click
    /// or a wheel step, seen in [`Self::keyboard`] — clears it. The executable sets it when
    /// started without a session file ([`Self::with_welcome`]).
    welcome: bool,
    /// The entries pane's rect as last drawn, for the MCP screenshot's "entries" target;
    /// `None` while the welcome screen takes the central panel.
    entries_rect: Option<egui::Rect>,
    /// The pending screenshot: what it
    /// is for (a plot export, a view export, the clipboard or an MCP request), and the slot
    /// [`Self::request_shot`]'s `request_screenshot` callback fills; [`Self::finish_shot`] takes
    /// it on a later frame. While one is pending a second request is ignored.
    shot: Option<(ShotTarget, ShotSlot)>,
    /// Whether the app asked the window to close (File ▸ Quit, or the close button once the
    /// unsaved changes are settled).
    quitting: bool,
    /// The window title last sent to the window, so it is sent only when it
    /// changes.
    sent_title: Option<String>,
    /// The app end of the windowed `--mcp` mode's request channel: the MCP server thread's
    /// requests, drained by [`Self::poll`] and dispatched as [`Action::Mcp`], so
    /// the server's engine jobs run on this app's engine host. `None` in the plain window
    /// (and in the headless server, which has no window at all).
    mcp_requests: Option<Receiver<McpRequest>>,
    /// The app end of the windowed `--mcp` mode's notify channel: [`Self::poll`] sends one
    /// ping whenever the session's entries have changed, and the server thread turns each
    /// ping into `notifications/resources/updated` for subscribed MCP clients. `None` in the
    /// plain window.
    mcp_notify: Option<Sender<()>>,
    /// The session's entries revision last pinged on `mcp_notify`, so a frame pings only when
    /// the entries actually changed since the last ping.
    notified_revision: u64,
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
    /// [`crate::worker::command`] — but only with the first engine command: the window opens
    /// without waiting for a worker. See [`AkinoApp::with_worker_command`].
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
    /// A new app over `engine`, whose host hands it over on the first engine request,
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
    /// built-in command registry restricted to symplex's capabilities, its default key map and
    /// the menu bar's data built from it, both in English until a preference or the system
    /// locale says otherwise ([`Self::refresh_menus`]). Fails only if a bundled font cannot
    /// be loaded.
    fn build(factory: EngineFactory<E>) -> Result<Self, RenderError> {
        let registry = Registry::builtin().restricted_to(&SymplexEngine::new().capabilities());
        let keymap = KeyMap::defaults(&registry);
        let state = AppState::new();
        let menus_format = state.prefs.copy_format;
        let menus: Rc<[Menu]> = registry.menus_with(menus_format).into();
        let seen_replacements = state.session.replacements();
        Ok(Self {
            font: LoadedFont::new(MathFont::default())?,
            glyphs: AtlasTextures::default(),
            state,
            registry,
            keymap,
            menus,
            menus_format,
            machine: KeyMachine::new(),
            from_keys: false,
            scrolled_to: ScrolledTo::new(),
            palette_scrolled: None,
            cache: LayoutCache::new(),
            replaced_layouts: 0,
            preview: None,
            error_mark: None,
            rows: EntryRows::new(),
            seen_replacements,
            host: EngineHost::new(factory),
            whichkey: WhichKey::new(),
            form: Form::new(),
            menu: MenuBar::new(),
            plot: PlotPane::new(),
            help: HelpPane::new(),
            config: crate::config::ConfigDir::none(),
            chooser: None,
            dialog: None,
            open_on_start: None,
            welcome: false,
            entries_rect: None,
            shot: None,
            quitting: false,
            sent_title: None,
            mcp_requests: None,
            mcp_notify: None,
            notified_revision: 0,
            engine: PhantomData,
        })
    }

    /// The app with its config directory: the
    /// preferences, the key map and the recent files are read from it, the session starts with
    /// the preferred settings, the math font and size follow the preferences, the registry and
    /// the menus take the preferences' language, and every issue found shows in the status
    /// line, joined by `; `. `SaveRecent` writes the recent-files file.
    pub fn with_config(mut self, config: crate::config::ConfigDir) -> Self {
        let (prefs, mut issues) = config.load_preferences_for(self.state.system_lang);
        let lang = prefs.language.resolve(self.state.system_lang);
        let (keymap, keymap_issues) = config.load_keymap_in(&self.registry, lang);
        issues.extend(keymap_issues);
        self.state.prefs = prefs.clone();
        self.state.session = prefs.new_session();
        self.state.saved_revision = self.state.session.revision();
        self.state.recent = config.load_recent();
        self.keymap = keymap;
        self.refresh_menus();
        self.apply_font(&prefs, &mut issues);
        // At construction, before any frame: the one status message set directly, not
        // through `update()`.
        if !issues.is_empty() {
            self.state.error(issues.join("; "));
        }
        self.config = config;
        self
    }

    /// The app with the operating system's locale: the state's system language is the
    /// locale's ([`Lang::from_locale`]), which the `Auto` language preference follows —
    /// `None`, no locale known, is English. Call it before [`Self::with_config`], whose issues
    /// are written in the language it resolves to.
    pub fn with_system_locale(mut self, locale: Option<&str>) -> Self {
        self.state.system_lang = Lang::from_locale(locale);
        self.refresh_menus();
        self
    }

    /// Sets the registry's language and rebuilds the cached menus when the state's language or
    /// its copy format changed — a loaded, saved or reset preference changes either, and the
    /// system locale the language. The key map reads only ids, modes and keys, so it stays.
    fn refresh_menus(&mut self) {
        let lang = self.state.lang();
        if self.registry.lang() == lang && self.menus_format == self.state.prefs.copy_format {
            return;
        }
        self.registry.set_lang(lang);
        self.build_menus();
    }

    /// Builds the cached menus from the registry and the preferred copy format.
    fn build_menus(&mut self) {
        self.menus_format = self.state.prefs.copy_format;
        self.menus = self.registry.menus_with(self.menus_format).into();
    }

    /// Applies the preferences' math font: the
    /// font switches through [`MathFont::by_name`] and [`LoadedFont::new`] — an unknown name
    /// keeps the current font, and a load failure adds the issue `preferences: math_font:
    /// <error>` to `issues` — and the formula caches start over when the font changes, since
    /// they assume the font never changes. The math size needs nothing here:
    /// [`Self::math_size`] reads the preferences.
    fn apply_font(&mut self, prefs: &Preferences, issues: &mut Vec<String>) {
        if let Some(font) = MathFont::by_name(&prefs.math_font) {
            match LoadedFont::new(font) {
                Ok(loaded) => {
                    // The formula caches assume the font never changes: start them over when
                    // the new font is not the current one.
                    if loaded.font().name != self.font.font().name {
                        self.reset_formula_caches();
                    }
                    self.font = loaded;
                }
                Err(error) => {
                    let detail = acas_i18n::Text::plain(error.to_string());
                    let issue = acas_commands::key_issue("math_font", detail);
                    issues.push(issue.render(self.state.lang()));
                }
            }
        }
    }

    /// Starts the formula caches over — the layout cache, the entry list's row metrics and
    /// the author preview. A font change invalidates them all, and so does a whole-session
    /// replacement: entry ids are only unique within one replacement. The layout count carries
    /// over, so [`Self::layouts`] counts since the app started.
    fn reset_formula_caches(&mut self) {
        self.replaced_layouts += self.cache.layouts();
        self.cache = LayoutCache::new();
        self.rows = EntryRows::new();
        self.preview = None;
    }

    /// The app with the commands `ids` greyed (tests grey one with this): the registry and the
    /// menus built from it.
    pub fn with_unavailable(mut self, ids: &[&str]) -> Self {
        self.registry = self.registry.with_unavailable(ids);
        self.build_menus();
        self
    }

    /// The app that opens the session file `path` as it starts, as File ▸ Open would —
    /// the title, the status line and the recent files follow — or says why it could not.
    pub fn with_open(mut self, path: std::path::PathBuf) -> Self {
        self.open_on_start = Some(path);
        self
    }

    /// The app that shows the welcome screen: the executable sets this when it is
    /// started without a session file, so a bare `akinocas` shows it in the entry list's space
    /// until the first user action.
    pub fn with_welcome(mut self) -> Self {
        self.welcome = true;
        self
    }

    /// Whether the welcome screen is still shown.
    pub fn welcome(&self) -> bool {
        self.welcome
    }

    /// The app with this file chooser; without one, every dialog
    /// is answered as cancelled.
    pub fn with_chooser(mut self, chooser: impl crate::files::FileChooser + 'static) -> Self {
        self.chooser = Some(Box::new(chooser));
        self
    }

    /// The app with the app end of the windowed `--mcp` mode's request channel:
    /// [`Self::poll`] drains it, dispatching every request as [`Action::Mcp`], so
    /// the server's engine jobs run on this app's engine host and each reply leaves on the
    /// request's own channel when its job answers.
    pub fn with_mcp_requests(mut self, requests: Receiver<McpRequest>) -> Self {
        self.mcp_requests = Some(requests);
        self
    }

    /// The app with the app end of the windowed `--mcp` mode's notify channel:
    /// [`Self::poll`] sends one ping whenever the session's entries have changed, and the
    /// server thread turns each ping into `notifications/resources/updated` for subscribed
    /// clients. The last-pinged entries revision starts at the session's current one, so
    /// changes made before the channel was attached are not replayed.
    pub fn with_mcp_notify(mut self, notify: Sender<()>) -> Self {
        self.mcp_notify = Some(notify);
        self.notified_revision = self.state.session.entries_revision();
        self
    }

    /// One whole frame: [`Self::poll`], then the window drawn into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll(ui.ctx());
        self.draw(ui);
    }

    /// The work that needs no drawing, so it also runs while the window is not shown: opens
    /// the session file given on the command line, if any, drains the engine host's replies
    /// and the MCP request channel, and holds back a close of the window.
    pub fn poll(&mut self, ctx: &egui::Context) {
        // A session file given on the command line opens on the first call, before anything
        // else reads the state — read exactly as the runtime answers `Effect::ReadFile`
        // ([`read_answer`]) and the answer dispatched, so every effect (the title, the status
        // line, the recent files) follows as for File ▸ Open.
        if let Some(path) = self.open_on_start.take() {
            // A session file given on the command line replaces the welcome screen.
            self.welcome = false;
            let mut answer = read_answer(path);
            // In the windowed `--mcp` mode the client works on the session while the window
            // starts, so a question answered later would replace what it did: a file that
            // cannot be read whole is refused at once.
            if self.mcp_requests.is_some()
                && let Action::FileRead(_, text) = &answer
                && let Err(error) = Session::from_json(text)
            {
                let refusal = localize::open_failed(self.state.lang(), &error);
                answer = Action::Notice(MessageKind::Error, refusal);
            }
            self.dispatch(ctx, answer);
        }
        // Let the engine thread wake this context when it sends a reply, so the answer shows
        // without any input; cloning the context is cheap, so repeat it every call.
        self.host.set_waker(ctx.clone());
        self.collect_replies(ctx);
        // The windowed `--mcp` mode: drain the server thread's request channel, dispatching
        // each request as `Action::Mcp` through the normal path — its engine jobs go to the
        // host like any other command's, and the reply leaves on the request's channel when
        // the job answers. A closed channel (the server is gone) just ends the loop. A request
        // changes the session like a key press, so it clears the welcome screen.
        loop {
            let Some(request) = self.mcp_requests.as_ref().and_then(|rx| rx.try_recv().ok()) else {
                break;
            };
            self.welcome = false;
            // A screenshot is captured from the app's own pixels, so it is intercepted here
            // instead of going through `update()`: [`Self::mcp_shot`] starts the shot (or
            // answers the error at once) and [`Self::finish_shot`] replies the PNG.
            if let McpRequestKind::Screenshot { target } = &request.kind {
                self.mcp_shot(ctx, target, request.reply.clone());
                continue;
            }
            self.dispatch(ctx, Action::Mcp(request));
        }
        // The windowed `--mcp` mode's entries-change ping, after the drain loop so a request
        // of this call is covered too: when the entries revision moved since the last pinged
        // one, send one ping on the notify channel — the server thread's drain task turns it
        // into `notifications/resources/updated` for subscribed MCP clients, so typing in the
        // window notifies them too, not only tool calls. The plain window has no channel, so
        // it never tracks the field.
        if let Some(notify) = &self.mcp_notify {
            let revision = self.state.session.entries_revision();
            if revision != self.notified_revision {
                self.notified_revision = revision;
                let _ = notify.send(());
            }
        }
        self.intercept_close(ctx);
    }

    /// Draws the window into `ui` and runs the key machine on this frame's events.
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_dialog(&ctx);
        self.finish_shot(&ctx);
        self.sync_title(&ctx);
        sync_theme(&self.state.prefs, &ctx);
        // The menu bar's data, shared by the keyboard layer and the bar itself — rebuilt with
        // the registry on a language change, never mid-frame.
        let menus = self.menus.clone();
        self.keyboard(&ctx, &menus);
        // A focus request left by the menu layer (the first item of a menu opened from the
        // keyboard, a submenu button after Esc): applied before any widget, as the author
        // line's and a form field's are.
        if let Some(id) = self.menu.focus_request.take() {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        // The which-key popup's state follows the key machine's pending prefix: no prefix, none
        // pending; a new or changed prefix, started now.
        self.whichkey.update(self.machine.pending(), ctx.time());
        if self.state.busy() {
            // The engine works on its own thread: only the status line's running time changes
            // on its own, so a slow repaint is enough — the reply itself wakes the UI through
            // the host's waker.
            ctx.request_repaint_after(REPAINT_WHILE_BUSY);
        }
        self.focus_author(&ctx);
        self.form.focus(&self.state, &ctx);
        // The command palette's query field: in Palette mode it holds the focus, like the
        // author line's and a form field's.
        crate::palette::focus(&self.state, &ctx);
        // A whole-session replacement — the command-line open, an MCP reset, the dialog's
        // answer, File ▸ New from the keyboard, all dispatched above — brings entries whose
        // ids are only unique within one replacement, so the formula caches keyed by entry id
        // start over before any panel draws them.
        let replacements = self.state.session.replacements();
        if replacements != self.seen_replacements {
            self.reset_formula_caches();
            self.seen_replacements = replacements;
        }
        // The menu bar:
        // declared first, as the window's top panel.
        let menu_panel = egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui, &menus));
        // The interface language of the frame's fixed texts, read once so every panel drawn
        // below agrees with the menu bar's data, cloned above.
        let lang = self.state.lang();
        let status = self.state.status_line(&self.registry);
        let time = self.host.time_text(lang);
        let math_size = self.math_size();
        let style = acas_commands::display_style(
            self.state.session.settings(),
            self.state.prefs.default_digits(),
        );
        let mut painter = FormulaPainter::new(
            &self.font,
            &mut self.glyphs,
            &mut self.cache,
            math_size,
            style,
        );
        // Declared before the author panel so the status line is the lowest panel.
        let status_panel = egui::Panel::bottom("status")
            .show(ui, |ui| crate::status::show(&status, time.as_deref(), ui));
        // The author line edits a copy of the text; an edit goes back through `update()` as
        // `Action::AuthorEdit` after the panels, as the palette's query does.
        // A click on the line is reported too, for the author-mode entry below; the hint is set
        // only in Author mode.
        let author_out = egui::Panel::bottom("author")
            .show(ui, |ui| {
                crate::author::show(
                    &self.state.author,
                    &self.state.session,
                    crate::author::Texts::new(
                        lang,
                        self.state.mode == Mode::Author,
                        self.state.editing.is_some(),
                    ),
                    &mut self.preview,
                    &mut self.error_mark,
                    &mut painter,
                    ui,
                )
            })
            .inner;
        // The form panel: declared after the author panel, so it sits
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
        // The demo panel: declared after the form panel, so it sits above it — a bottom panel
        // like the form's, shown while a playback is active. Its actions are collected while
        // drawing and dispatched after the panels, as the form panel's are.
        let demo_actions = if let DemoStatus::Playing(playback) = &self.state.demo {
            egui::Panel::bottom("demo")
                .show(ui, |ui| crate::demo::show(playback, lang, ui))
                .inner
        } else {
            Vec::new()
        };
        // The plot pane: declared before
        // the CentralPanel, so the entry list takes what is left — right of it when the pane is
        // Beside, below it when Under, nothing when Hidden. While the help pane is open
        // it takes the plot pane's place instead —
        // declared just as early, and the plot pane reports no frame. The help pane's `show`
        // runs every frame, also while it is closed, so it can reset its rect and offset then.
        crate::help::show(
            &self.state,
            &self.registry,
            &self.keymap,
            &mut self.help,
            ui,
        );
        // The plot pane's actions (the pane's size and the mouse's) are collected while drawing
        // and dispatched after the panels, as the form panel's are, so the state is not mutated
        // while they borrow it.
        let plot_actions = if self.state.help.is_some() {
            self.plot.hide();
            Vec::new()
        } else {
            crate::plot::show(&self.state, &mut self.plot, ui)
        };
        // The entry list (the CentralPanel): its mouse actions — a click on a row's
        // `Action::Highlight(n)`, a `Ctrl`/`Cmd` + wheel zoom step over the list — are
        // collected while drawing and dispatched after the panels, so the state is not mutated
        // while the list borrows it.
        // While the welcome screen is shown, it takes the entry list's space (the central
        // panel); the menu bar, the author line and the status line stay.
        let welcome = self.welcome;
        let welcome_font = self.font.font().name;
        let welcome_size = self.state.prefs.math_size as f32;
        let central = egui::CentralPanel::default().show(ui, |ui| {
            if welcome {
                crate::welcome::show(ui, welcome_font, welcome_size, lang);
                Vec::new()
            } else {
                crate::entries::show(
                    &self.state,
                    &mut self.scrolled_to,
                    &mut self.rows,
                    &mut painter,
                    ui,
                )
            }
        });
        // The entries pane's rect as last drawn, for the MCP screenshot's "entries" target;
        // `None` while the welcome screen takes the central panel.
        self.entries_rect = if welcome {
            None
        } else {
            Some(central.response.rect)
        };
        let entry_actions = central.inner;
        for action in entry_actions
            .into_iter()
            .chain(plot_actions)
            .chain(form_actions)
            .chain(demo_actions)
        {
            self.dispatch(&ctx, action);
        }
        if let Some(text) = author_out.edit {
            self.dispatch(&ctx, Action::AuthorEdit(text));
        }
        // A click on the author line while the mode is not Author enters Author mode, running
        // the commands [`author_click_commands`] lists for the mode; in the other modes a click
        // does nothing.
        if author_out.clicked && self.state.mode != Mode::Author {
            for &id in author_click_commands(self.state.mode) {
                self.dispatch(&ctx, Action::Run(CommandId::new(id)));
            }
        }
        // The which-key popup floats above everything, just above the status line.
        self.whichkey.show(
            &ctx,
            &self.keymap,
            &self.registry,
            self.state.mode,
            status_panel.response.rect.height(),
        );
        // The command palette: a floating area drawn last, so it floats above everything,
        // anchored top-centre just below the menu bar. Its edits are collected while drawing and
        // dispatched after, so the state is not mutated while it is drawn (as the form
        // panel's are).
        let palette_actions = crate::palette::show(
            &self.state,
            &self.registry,
            &self.keymap,
            &mut self.palette_scrolled,
            &ctx,
            menu_panel.response.rect.height(),
        );
        for action in palette_actions {
            self.dispatch(&ctx, action);
        }
        // The menu bar's mode/popup sync: a popup open while the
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
        // The welcome screen disappears on any first action — a key, a click or a wheel step.
        // The event itself is processed as usual, so the first key both dismisses the screen and
        // runs its command. A pointer move is no action.
        if self.welcome
            && events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key { .. }
                        | egui::Event::Copy
                        | egui::Event::PointerButton { .. }
                        | egui::Event::MouseWheel { .. }
                )
            })
        {
            self.welcome = false;
        }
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
    /// option and moves on.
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
                self.from_keys = true;
                self.dispatch(ctx, Action::Run(id));
                self.from_keys = false;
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
                    && is_choice(&field.kind)
                {
                    // `←`/`→` step through the focused choice's options, wrapping, keeping the
                    // focus.
                    self.dispatch(ctx, Action::FormStep(focus, step));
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
    /// jobs through the host, on the engine's own thread, the file writes
    /// and reads in the runtime — and runs the effects the runtime leaves to the app:
    /// every [`acas_commands::Effect::InsertText`] it produced is inserted at the caret (F3/F4;
    /// see [`Self::insert_text`]), [`acas_commands::Effect::CopyText`] goes to the clipboard
    /// (Edit ▸ Copy as text / LaTeX), [`acas_commands::Effect::Quit`] closes the window
    /// (File ▸ Quit), [`acas_commands::Effect::ChooseFile`] starts the chooser's dialog (or is
    /// answered as cancelled when there is no chooser), and
    /// [`acas_commands::Effect::SaveRecent`] writes the recent-files file in the config
    /// directory, and [`acas_commands::Effect::SavePreferences`] applies the math font, size
    /// and language at once and writes the preferences file, and
    /// [`acas_commands::Effect::ExportPlot`] / [`acas_commands::Effect::CopyPlotImage`] write the
    /// plot's picture and [`acas_commands::Effect::ExportView`] writes the window's view as a
    /// PNG: the SVG is built from the pane's curves and written at once, answered with
    /// `FileWritten`/`FileFailed` (purpose `ExportPlot`), while the PNG export, the clipboard
    /// copy and the view export need a screenshot, so they start one ([`Self::request_shot`]) and
    /// are finished on a later frame ([`Self::finish_shot`]). An accept of the author line that
    /// fails — an expression that does not parse, a comment with a link to a missing entry —
    /// is marked, so the line shows the error.
    pub(crate) fn dispatch(&mut self, ctx: &egui::Context, action: Action) {
        // Whether this is an accept of the author line, noted before the action is moved.
        let accept = matches!(&action, Action::Run(id) if is_accept_command(id));
        let mode = self.state.mode;
        let effects =
            crate::runtime::dispatch(&mut self.state, &self.registry, &mut self.host, action);
        // A mode change the key machine did not cause —
        // a click on the menu bar or the plot, the menu layer's keys — drops a pending prefix,
        // so the next key is not read as its continuation in the new mode.
        if self.state.mode != mode && !self.from_keys {
            self.machine.reset();
        }
        if accept {
            self.mark_parse_error(ctx);
        }
        // Answers the app produces at once — a dialog cancelled because there is no chooser, an
        // SVG written — dispatched after the effect loop, so they do not recurse into it.
        let mut follow_ups = Vec::new();
        for effect in effects {
            match effect {
                Effect::InsertText(text) => self.insert_text(ctx, &text),
                // The help pane scrolls on the next draw.
                Effect::ScrollHelp(step) => self.help.scroll(step),
                // Edit ▸ Copy as text / LaTeX / MathML: the clipboard is the app's.
                Effect::CopyText(text) => ctx.copy_text(text),
                // File ▸ Quit: close the app window.
                Effect::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                }
                // Start the chooser's dialog for the request; while a dialog is open a
                // second request is ignored, and with no chooser the dialog is cancelled.
                Effect::ChooseFile(request) => {
                    if self.dialog.is_none() {
                        if let Some(chooser) = self.chooser.as_mut() {
                            chooser.start(&request, self.state.lang(), ctx);
                            self.dialog = Some(request.purpose);
                        } else {
                            follow_ups.push(Action::FileChosen(request.purpose, None));
                        }
                    }
                }
                // Store the recent-file list in the config directory.
                Effect::SaveRecent(recent) => {
                    if let Err(error) = self.config.save_recent(&recent) {
                        follow_ups.push(Action::Notice(
                            MessageKind::Error,
                            acas_i18n::format_or(
                                self.state.lang(),
                                "msg-recent-failed",
                                &[("reason", &error)],
                                &format!("recent files: {error}"),
                            ),
                        ));
                    }
                }
                // Apply the new math font and language at once, then write the preferences
                // file; a failed write shows on the status line (`preferences: …`) but the
                // appearance stays applied.
                Effect::SavePreferences(prefs) => {
                    let mut issues = Vec::new();
                    self.apply_font(&prefs, &mut issues);
                    self.refresh_menus();
                    if let Err(error) = self.config.save_preferences(&prefs) {
                        let issue = acas_commands::preferences_issue(error);
                        issues.push(issue.render(self.state.lang()));
                    }
                    if !issues.is_empty() {
                        follow_ups.push(Action::Notice(MessageKind::Error, issues.join("; ")));
                    }
                }
                // The SVG is built from the pane's curves and written at once; the PNG, the
                // clipboard copy and the view export need a screenshot, finished on a later
                // frame ([`Self::finish_shot`]).
                Effect::ExportPlot { path, format } => match format {
                    PlotFormat::Svg => {
                        let svg = crate::plot::svg_of(&self.state, &mut self.plot);
                        follow_ups.push(write_answer(
                            FilePurpose::ExportPlot,
                            path,
                            svg.as_bytes(),
                        ));
                    }
                    PlotFormat::Png => self.request_shot(ctx, ShotTarget::Png(path)),
                },
                Effect::CopyPlotImage => self.request_shot(ctx, ShotTarget::Clipboard),
                // File ▸ Export view as PNG: a screenshot of the whole window.
                Effect::ExportView { path } => self.request_shot(ctx, ShotTarget::ViewPng(path)),
                // Run by the runtime itself, never returned.
                Effect::RunEngine(..)
                | Effect::CancelEngine(_)
                | Effect::WriteFile { .. }
                | Effect::ReadFile(_) => {}
            }
        }
        for action in follow_ups {
            self.dispatch(ctx, action);
        }
    }

    /// Answers an MCP `screenshot` request for `target` (`window`, `entries` or `plot`): an
    /// unknown target, a target that is not on screen (the plot pane hidden, the welcome screen
    /// over the entries) or an already pending shot is answered at once as a
    /// [`McpReply::Text`] error; otherwise the shot starts as [`ShotTarget::Mcp`] and
    /// [`Self::finish_shot`] replies the cropped PNG as [`McpReply::Image`].
    fn mcp_shot(&mut self, ctx: &egui::Context, target: &str, reply: ReplyTx) {
        // An unknown target is answered at once.
        if !McpRequestKind::is_screenshot_target(target) {
            let error = McpRequestKind::unknown_screenshot_target(target);
            let _ = reply.0.send(McpReply::Text(Err(error)));
            return;
        }
        // A known target that is not on screen — the plot pane hidden, the welcome screen over
        // the entries — is answered at once too.
        if self.shot_rect(ctx, target).is_none() {
            let _ = reply.0.send(McpReply::Text(Err(offscreen_reason(target))));
            return;
        }
        // While a shot is pending, a second request is answered at once instead of queueing.
        if self.shot.is_some() {
            let _ = reply.0.send(McpReply::Text(Err(
                "a screenshot is already in progress".to_owned()
            )));
            return;
        }
        self.request_shot(
            ctx,
            ShotTarget::Mcp {
                target: target.to_owned(),
                reply,
            },
        );
    }

    /// The screen rect of the screenshot target `target`: the whole window for `window`, the
    /// entries pane as last drawn for `entries`, the plot pane's data area for `plot`; `None`
    /// for any other target, or when the pane is not on screen.
    fn shot_rect(&self, ctx: &egui::Context, target: &str) -> Option<egui::Rect> {
        match target {
            "window" => Some(ctx.content_rect()),
            "entries" => self.entries_rect,
            "plot" => self.plot.frame(),
            _ => None,
        }
    }

    /// Starts a screenshot for `target` (plot PNG export, view PNG export, Copy plot as image,
    /// an MCP request): asks egui for a screenshot of the window — the callback stores the
    /// image in [`Self::shot`] and asks for a repaint, so the next frame finishes the shot
    /// ([`Self::finish_shot`]). While a shot is pending a second request is ignored.
    fn request_shot(&mut self, ctx: &egui::Context, target: ShotTarget) {
        if self.shot.is_some() {
            return;
        }
        let slot = Arc::new(Mutex::new(None));
        let filled = Arc::clone(&slot);
        let repaint = ctx.clone();
        ctx.request_screenshot(move |image| {
            *lock(&filled) = Some(image);
            repaint.request_repaint();
        });
        self.shot = Some((target, slot));
        ctx.request_repaint();
    }

    /// Finishes a pending screenshot once egui delivered it and the rect to crop is known: the
    /// plot exports crop to the plot pane's frame — the image is then encoded and written as a
    /// PNG, answered `FileWritten`/`FileFailed` (purpose `ExportPlot`), or put on the
    /// clipboard — the view export crops to the whole window and its PNG is written the same way
    /// (purpose `ExportView`), while an MCP shot crops its own target's rect and its PNG's
    /// bytes are replied as [`McpReply::Image`] (or a [`McpReply::Text`] error when the target
    /// is not on screen or the encoding fails).
    fn finish_shot(&mut self, ctx: &egui::Context) {
        // The pending shot's crop rect — the plot pane's frame for the plot exports, the whole
        // window for the view export, the MCP target's own rect for a screenshot request — and
        // whether it is an MCP shot.
        let (rect, is_mcp) = match &self.shot {
            Some((ShotTarget::Mcp { target, .. }, _)) => (self.shot_rect(ctx, target), true),
            Some((ShotTarget::ViewPng(_), _)) => (self.shot_rect(ctx, "window"), false),
            Some(_) => (self.plot.frame(), false),
            None => return,
        };
        // A plot export whose pane hid before the image arrived is answered at once — a failed
        // export or a status error — so later shots are not blocked by it and it is not
        // finished later with a wrong crop. An MCP shot waits for the image instead and is
        // replied below.
        if !is_mcp && rect.is_none() {
            let answer = match self.shot.take() {
                Some((ShotTarget::Png(path), _)) => Action::FileFailed(
                    FilePurpose::ExportPlot,
                    path,
                    acas_i18n::text_or(
                        self.state.lang(),
                        "msg-pane-hidden",
                        "the plot pane is hidden",
                    ),
                ),
                Some((ShotTarget::Clipboard, _)) => Action::Notice(
                    MessageKind::Error,
                    acas_i18n::text_or(
                        self.state.lang(),
                        "msg-copy-plot-pane-hidden",
                        "Copy plot: the plot pane is hidden",
                    ),
                ),
                _ => return,
            };
            self.dispatch(ctx, answer);
            return;
        }
        let Some(image) = self.shot.as_ref().and_then(|(_, slot)| lock(slot).take()) else {
            return;
        };
        let Some((target, _)) = self.shot.take() else {
            return;
        };
        let ppp = ctx.pixels_per_point();
        match target {
            ShotTarget::Png(path) => {
                // The pane is on screen, as checked above, so its frame is known.
                let Some(rect) = rect else { return };
                let answer = match crate::export::png_of(&image, rect, ppp) {
                    Ok(bytes) => write_answer(FilePurpose::ExportPlot, path, &bytes),
                    Err(error) => Action::FileFailed(FilePurpose::ExportPlot, path, error),
                };
                self.dispatch(ctx, answer);
            }
            ShotTarget::ViewPng(path) => {
                // The whole window is always on screen, so its rect is known.
                let Some(rect) = rect else { return };
                let answer = match crate::export::png_of(&image, rect, ppp) {
                    Ok(bytes) => write_answer(FilePurpose::ExportView, path, &bytes),
                    Err(error) => Action::FileFailed(FilePurpose::ExportView, path, error),
                };
                self.dispatch(ctx, answer);
            }
            ShotTarget::Clipboard => {
                let Some(rect) = rect else { return };
                ctx.copy_image(image.region(&rect, Some(ppp)));
                self.dispatch(
                    ctx,
                    Action::Notice(
                        MessageKind::Info,
                        acas_i18n::text_or(self.state.lang(), "msg-copied-plot", "Copied the plot"),
                    ),
                );
            }
            ShotTarget::Mcp { target, reply } => match rect {
                Some(rect) => match crate::export::png_of(&image, rect, ppp) {
                    Ok(bytes) => {
                        let _ = reply.0.send(McpReply::Image(bytes));
                    }
                    Err(error) => {
                        let _ = reply.0.send(McpReply::Text(Err(error)));
                    }
                },
                None => {
                    let _ = reply.0.send(McpReply::Text(Err(offscreen_reason(&target))));
                }
            },
        }
    }

    /// The open file dialog's answer, if the chooser has one this frame: it goes back to
    /// `update()` as `FileChosen` with the request's purpose, and the dialog is free again.
    fn poll_dialog(&mut self, ctx: &egui::Context) {
        let Some(purpose) = self.dialog else {
            return;
        };
        let Some(answer) = self.chooser.as_mut().and_then(|chooser| chooser.poll()) else {
            return;
        };
        self.dialog = None;
        self.dispatch(ctx, Action::FileChosen(purpose, answer));
    }

    /// The window's close button: the close is cancelled and routed through
    /// `CloseRequested`, so the unsaved form can settle it first; once the app is quitting, the
    /// close goes through.
    fn intercept_close(&mut self, ctx: &egui::Context) {
        if !self.quitting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dispatch(ctx, Action::CloseRequested);
        }
    }

    /// The window title follows the state; it is sent only when it changes.
    fn sync_title(&mut self, ctx: &egui::Context) {
        let title = self.state.title();
        if self.sent_title.as_ref() != Some(&title) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.sent_title = Some(title);
        }
    }

    /// Error display: when an accept of the author line (`author.accept` /
    /// `author.accept_simplify`) leaves the app in Author mode with the line unchanged because
    /// it failed — an expression that does not parse, a comment with a link to a missing
    /// entry —, put the caret at the error's span start through the text edit's stored state,
    /// and remember the failed text and its error span, so [`crate::author::show`] underlines
    /// the span while the text is unchanged. A line that is accepted (a parsed expression, a
    /// stored comment, a trailing-`=` guess refused while a job runs) and a blank line mark
    /// nothing; while the line edits a comment, a line that is not a comment marks nothing
    /// either — the app refuses it with a message instead.
    fn mark_parse_error(&mut self, ctx: &egui::Context) {
        if self.state.mode != Mode::Author || self.state.author.trim().is_empty() {
            return;
        }
        // The line is classified and parsed borrowed; its text is cloned only for the mark,
        // i.e. when it fails. A comment's error span counts the bytes of the line, as
        // `ErrorMark::new` expects.
        let span = match comment_line(&self.state.author, &self.state.session) {
            Some(Err(error)) => error.span,
            // A comment that stores cleanly marks nothing; while the line edits a comment, a
            // line that is not a comment is refused with a message instead of an underline.
            Some(Ok(_)) => return,
            None if self.state.editing.is_some() => return,
            None => {
                let Err(error) =
                    parse_input(&self.state.author, &self.state.session.parse_context())
                else {
                    return;
                };
                error.span
            }
        };
        let mark = ErrorMark::new(self.state.author.clone(), span);
        crate::form::set_caret(
            ctx,
            author_id(),
            CCursorRange::one(CCursor::new(mark.span.start)),
        );
        self.error_mark = Some(mark);
    }

    /// Inserts `text` at the caret of the text widget that owns the keyboard in this mode — the
    /// focused form field's edit (Form mode) or the author line (Author mode); F3/F4. The widget
    /// owns the caret, so the text goes in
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
            None => self.dispatch(ctx, Action::AuthorEdit(new_text)),
        }
    }

    /// Drains every reply the engine host has sent — each timed on the host's clock as
    /// it is collected — and feeds each into the dispatch: a job's answer becomes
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

    /// The focus of the author line: in Author mode the line holds the keyboard focus; in any
    /// other mode its focus is surrendered.
    fn focus_author(&self, ctx: &egui::Context) {
        crate::form::hold_focus(ctx, author_id(), self.state.mode == Mode::Author);
    }

    /// How many times a formula was laid out (MathML, parse and layout) since the app started:
    /// the entries and the author preview. A repaint that changes nothing adds none.
    pub fn layouts(&self) -> u64 {
        self.replaced_layouts + self.cache.layouts()
    }

    /// Whether an engine job is running (the engine works on its own thread).
    pub fn busy(&self) -> bool {
        self.state.busy()
    }

    /// Every engine request the app has sent, in order (for tests: the engine itself lives on
    /// its own thread).
    pub fn requests(&self) -> &[EngineRequest] {
        self.host.requests()
    }

    /// The glyph atlas and its textures.
    pub fn glyphs(&self) -> &AtlasTextures {
        &self.glyphs
    }

    /// The session's file, if it was saved or opened.
    pub fn file(&self) -> Option<&std::path::Path> {
        self.state.file.as_deref()
    }

    /// The recent files, newest first.
    pub fn recent(&self) -> &[std::path::PathBuf] {
        &self.state.recent
    }

    /// The window title the app keeps on the window.
    pub fn title(&self) -> String {
        self.state.title()
    }

    /// Whether the app asked the window to close (File ▸ Quit, or the close button once the
    /// unsaved changes are settled; for tests).
    pub fn quitting(&self) -> bool {
        self.quitting
    }

    /// The preferences in use.
    pub fn prefs(&self) -> &acas_commands::Preferences {
        &self.state.prefs
    }

    /// The interface language: the language preference resolved against the system's language.
    pub fn lang(&self) -> Lang {
        self.state.lang()
    }

    /// The math font's name.
    pub fn math_font(&self) -> &str {
        self.font.font().name
    }

    /// The math size in points at the current zoom step: the preferences'
    /// `math_size` (22 by default) scaled by 1.1 per step.
    pub fn math_size(&self) -> f32 {
        self.state.prefs.math_size as f32 * 1.1_f32.powi(self.state.zoom)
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

    /// The open command form, if any — the panel draws it, and in
    /// Form mode its focused field takes the keyboard.
    pub fn form(&self) -> Option<&acas_commands::FormState> {
        self.state.form.as_ref()
    }

    /// The open command palette, if any (for tests) — the panel draws it, and in Palette mode
    /// its query field takes the keyboard.
    pub fn palette(&self) -> Option<&acas_commands::PaletteState> {
        self.state.palette.as_ref()
    }

    /// The demo state — the active playback the panel draws (for tests).
    pub fn demo(&self) -> &DemoStatus {
        &self.state.demo
    }

    /// The status line's text: the pending message (an engine error) if there is one, else the
    /// highlighted entry's origin — `typed`, or `Simplify(#n)`.
    pub fn status_text(&self) -> String {
        self.state.status_text(&self.registry)
    }
    /// The plot pane's interaction state: the cross, the pane's size in pixels, trace and the
    /// current curve.
    pub fn plot_state(&self) -> &acas_commands::PlotState {
        &self.state.plot
    }

    /// The plot pane's data area (the frame inside the axes) in screen points, as last drawn;
    /// `None` while the pane is hidden.
    pub fn plot_rect(&self) -> Option<egui::Rect> {
        self.plot.frame()
    }

    /// The help pane's rect in screen points, as last drawn; `None` while it is closed.
    pub fn help_rect(&self) -> Option<egui::Rect> {
        self.help.rect()
    }

    /// The help pane's vertical scroll offset in points, as last drawn; 0 when closed.
    pub fn help_offset(&self) -> f32 {
        self.help.offset()
    }

    /// How many times a curve was sampled since the app started: a repaint that changes neither
    /// the curves, the view nor the pane's size samples none (like [`Self::layouts`] for
    /// formulas).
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
    /// The number style the formulas are written in.
    style: NumberStyle,
}

impl<'a> FormulaPainter<'a> {
    /// A painter over the app's `font`, `glyphs` and layout `cache`, typesetting at em `size`
    /// and writing numbers in `style`.
    fn new(
        font: &'a LoadedFont,
        glyphs: &'a mut AtlasTextures,
        cache: &'a mut LayoutCache,
        size: f32,
        style: NumberStyle,
    ) -> Self {
        Self {
            font,
            glyphs,
            cache,
            size,
            style,
        }
    }

    /// The em size this painter typesets formulas at, as bits (f32 is not `Eq`) — the size part
    /// of the cache keys (the zoom step's, [`AkinoApp::math_size`]).
    pub(crate) fn size_bits(&self) -> u32 {
        self.size.to_bits()
    }

    /// The number style this painter writes numbers in.
    pub(crate) fn style(&self) -> NumberStyle {
        self.style
    }

    /// The cached laid-out form of `entry`'s formula at `selection` (`None` = no selection, a
    /// root path = the whole entry): laid out at this painter's size and counted on the first
    /// use of the key, cached after; `None` for a comment or a failed layout — the failure is
    /// cached too, so it is not retried on every frame.
    pub(crate) fn entry_list(
        &mut self,
        entry: &Entry,
        selection: Option<&Path>,
    ) -> Option<Arc<DisplayList>> {
        self.cache
            .entry_list(entry, selection, self.font, self.size, self.style)
    }

    /// Lays out `expr` at this painter's size now — the author preview — counting it in the
    /// cache; `None` when the layout fails.
    pub(crate) fn layout_preview(&mut self, expr: &Expr) -> Option<Arc<DisplayList>> {
        self.cache
            .layout(expr, None, self.font, self.size, self.style)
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
    // eframe calls `logic` before every `ui`, and alone while the window is not shown.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

/// The slot a `request_screenshot` callback fills with the window's picture.
type ShotSlot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

/// What a pending screenshot is for:
/// see [`AkinoApp::request_shot`].
#[derive(Clone, Debug)]
pub(crate) enum ShotTarget {
    /// Encode the cropped screenshot as a PNG and write it to this path, answering
    /// `Action::FileWritten`/`Action::FileFailed` with purpose `FilePurpose::ExportPlot`.
    Png(PathBuf),
    /// Encode the screenshot cropped to the whole window as a PNG and write it to this path,
    /// answering `Action::FileWritten`/`Action::FileFailed` with purpose
    /// `FilePurpose::ExportView`.
    ViewPng(PathBuf),
    /// Put the cropped screenshot on the clipboard (`Context::copy_image`).
    Clipboard,
    /// An MCP `screenshot` request: capture `target` (`window`, `entries` or `plot`) and
    /// reply the cropped PNG's bytes as [`McpReply::Image`] on `reply`.
    Mcp {
        /// What to capture.
        target: String,
        /// Where the reply goes.
        reply: ReplyTx,
    },
}

/// Locks `mutex`, treating a poisoned lock as unlocked: the screenshot slot and the fake
/// chooser's queue are shared with a callback or a test, and neither cares about the other's
/// panic.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Why the screenshot target `target` is not on screen: the plot pane is hidden, or the
/// welcome screen covers the entries pane.
fn offscreen_reason(target: &str) -> String {
    match target {
        "plot" => "the plot pane is hidden".to_owned(),
        other => format!("the {other} pane is not on screen"),
    }
}

/// The step of a pressed `←` (−1) or `→` (+1) with plain modifiers (as the menu bar's arrows),
/// else `None`.
fn arrow_step(event: &egui::Event) -> Option<i32> {
    match event {
        egui::Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if crate::menu::is_plain(modifiers) => match key {
            egui::Key::ArrowLeft => Some(-1),
            egui::Key::ArrowRight => Some(1),
            _ => None,
        },
        _ => None,
    }
}

/// Applies the theme preference to egui, once each
/// time it differs from egui's: at the first frame (the preferences are read before there is a
/// context) and after View ▸ Theme or the preferences form changed it. The math ink and the
/// highlight are read from the visuals every frame ([`PaintColors::from_visuals`]), so nothing
/// cached needs to start over.
fn sync_theme(prefs: &Preferences, ctx: &egui::Context) {
    let wanted = match prefs.theme {
        Theme::System => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    };
    if ctx.options(|o| o.theme_preference) != wanted {
        ctx.set_theme(wanted);
    }
}

/// The commands a click on the author line runs to enter Author mode from `mode`: from Home or
/// Select `author.start` runs at once; from Plot `plot.exit` runs first, then `author.start`;
/// in any other mode (Author, Form, Menu, Palette, Help, Demo) a click does nothing.
fn author_click_commands(mode: Mode) -> &'static [&'static str] {
    match mode {
        Mode::Home | Mode::Select => &["author.start"],
        Mode::Plot => &["plot.exit", "author.start"],
        Mode::Author | Mode::Form | Mode::Menu | Mode::Palette | Mode::Help | Mode::Demo => &[],
    }
}
