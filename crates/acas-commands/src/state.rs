//! The app state `update()` changes: egui-free, so the whole
//! app logic is unit-tested. Also the shared helpers for a command's result: appending it with
//! its recorded arguments, and building those arguments.

use std::collections::BTreeMap;
use std::path::PathBuf;

use acas_expr::{Expr, ParseErrorKind, Path};
use acas_i18n::Lang;
use acas_session::{ArgValue, EntryId, Provenance, Session, SessionSettings};

use crate::build::as_reloaded;
use crate::demo::DemoStatus;
use crate::form::FormState;
use crate::palette::PaletteState;
use crate::plot::PlotState;
use crate::prefs::Preferences;
use crate::registry::Registry;
use crate::run::Pending;
use crate::spec::{CommandId, Mode};
use crate::status::{Message, MessageKind};

/// The smallest zoom step of the math size: [`AppState::zoom`] is clamped to
/// `ZOOM_MIN..=ZOOM_MAX`.
pub const ZOOM_MIN: i32 = -4;

/// The largest zoom step of the math size: [`AppState::zoom`] is clamped to
/// `ZOOM_MIN..=ZOOM_MAX`.
pub const ZOOM_MAX: i32 = 8;

/// Everything the app shows and changes, apart from the widgets' own state.
#[derive(Debug, Default)]
pub struct AppState {
    /// The session: entries, settings, definitions, undo.
    pub session: Session,
    /// The current mode; the key machine reads it before each event.
    pub mode: Mode,
    /// The open command form, if any: while one is open the mode is Form.
    pub form: Option<FormState>,
    /// The mode the current overlay was opened from: `form.cancel` and a
    /// successful submit, `menu.close`, `palette.close` and `help.close` return to it;
    /// `Default` gives Home.
    pub return_mode: Mode,
    /// The `return_mode`s of the enclosing overlays, outermost first: `enter_mode`
    /// pushes the current one when an overlay opens from another overlay (the menu bar can be
    /// clicked in Help, Palette or Form mode), `leave_mode` pops it back, so a nested overlay
    /// cannot clobber the outer one's return target.
    pub(crate) saved_return_modes: Vec<Mode>,
    /// The open command palette, if any: while one is open the mode is Palette; `None`
    /// outside Palette mode.
    pub palette: Option<PaletteState>,
    /// The page the help pane shows: while it is
    /// `Some` the mode is Help; `None` outside Help mode.
    pub help: Option<crate::help::HelpKind>,
    /// The highlighted entry, if any.
    pub highlight: Option<EntryId>,
    /// The link focus of the highlighted comment, as `(comment, index)`: the index of the
    /// focused link among the comment's links, read only while `comment` is the highlighted
    /// entry (0 otherwise). `link.next`/`link.prev` move it, `entry.activate` follows it;
    /// `None` until a link command runs on a comment.
    pub link: Option<(EntryId, usize)>,
    /// The selected part of the highlighted entry (`Path::root()` = the whole entry); `Some`
    /// in Select mode, in Author mode entered from Select, and in an overlay (menu, palette,
    /// form, help) opened from Select, so that F3/F4 paste the selected part into the author
    /// line; `None` otherwise — entering Plot mode drops it.
    pub selection: Option<Path>,
    /// The author line's text; its text field edits it directly.
    pub author: String,
    /// The comment the author line is editing; `None` when the line appends.
    pub editing: Option<EntryId>,
    /// The math size's zoom step, `ZOOM_MIN..=ZOOM_MAX`, 0 by default:
    /// `view.zoom_in`/`view.zoom_out` step it, clamped; not an undo step. The app maps a step
    /// to the math size.
    pub zoom: i32,
    /// The plot pane's cross, size, trace and current curve.
    pub plot: PlotState,
    /// The preferences: the time limit of every
    /// engine job, the default digits of the Approximate form, the settings of a new session and
    /// whether `P` simplifies with the engine before plotting.
    pub prefs: Preferences,
    /// The operating system's language, which the app sets at start-up (`En` by default);
    /// the `Auto` language preference resolves against it.
    pub system_lang: Lang,
    /// The session's file, if it was saved or opened.
    pub file: Option<PathBuf>,
    /// The session's revision when it was last saved, opened or made by New: the session is
    /// dirty when its revision differs. `u64::MAX`, which no revision reaches, for a session
    /// that was never the same as its file.
    pub saved_revision: u64,
    /// The recent files, newest first, at most [`crate::RECENT_LIMIT`]; the app
    /// fills it from the recent-files file at start-up.
    pub recent: Vec<PathBuf>,
    /// The command waiting for a save to finish (the unsaved form's `Save`).
    pub(crate) after_save: Option<crate::files::Continuation>,
    /// The revision being written by the pending session save, if any.
    pub(crate) writing: Option<u64>,
    /// The purpose of the file dialog the app has open, if any: while one is open
    /// a second dialog request is refused (see [`crate::files::choose_file`); the dialog's answer
    /// clears it (see [`crate::files::chosen`]).
    pub(crate) choosing: Option<crate::files::FilePurpose>,
    /// A status-line message (an error, a refusal, a note, a warning), shown until the next
    /// command; set through [`Self::error`], [`Self::info`], [`Self::warn`] and
    /// [`Self::show_engine_note`].
    pub message: Option<Message>,
    /// The demo playback, if a demo is playing: independent of the mode and of `busy()`, so a
    /// waiting demo is not busy and a menu overlay does not clear it.
    pub demo: DemoStatus,
    /// The next engine job's id; `run.rs` owns the counter.
    pub(crate) next_job: u64,
    /// The pending engine job, if one is running; while one is pending the app is busy and a
    /// second engine command is refused.
    pub(crate) pending: Option<Pending>,
}

impl AppState {
    /// An empty session in Home mode.
    pub fn new() -> Self {
        Self::default()
    }

    /// The interface language: the language preference resolved against the system's language.
    pub fn lang(&self) -> Lang {
        self.prefs.language.resolve(self.system_lang)
    }

    /// `english` in the interface language: the catalog's message `id`, else `english`.
    pub(crate) fn tr(&self, id: &str, english: &str) -> String {
        acas_i18n::text_or(self.lang(), id, english)
    }

    /// [`Self::tr`] for a message that takes arguments.
    pub(crate) fn trf(&self, id: &str, args: &[(&str, &str)], english: &str) -> String {
        acas_i18n::format_or(self.lang(), id, args, english)
    }

    /// Whether the session has changes not saved to its file: its revision
    /// differs from [`Self::saved_revision`].
    pub fn dirty(&self) -> bool {
        self.session.revision() != self.saved_revision
    }

    /// The window title: `AkinoCAS — <file name>`, or `AkinoCAS` with no file,
    /// followed by ` *` when [`Self::dirty`].
    pub fn title(&self) -> String {
        let file = self.file.as_ref().map_or_else(String::new, |file| {
            format!(" — {}", crate::files::file_name(file))
        });
        let dirty = if self.dirty() { " *" } else { "" };
        format!("AkinoCAS{file}{dirty}")
    }

    /// Whether an engine job is running: from its start until its answer — exactly while a job
    /// is pending.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Replaces the session's settings with `settings` through
    /// [`Session::set_settings`] — one undo step — when they differ from the current ones; a
    /// no-op when they are the same, so no undo step is recorded.
    pub(crate) fn commit_settings(&mut self, settings: SessionSettings) {
        if self.session.settings() != &settings {
            self.session.set_settings(settings);
        }
    }

    /// Sets the status message to the error `text` — a refusal, an engine failure, a cancelled
    /// job.
    pub fn error(&mut self, text: impl Into<String>) {
        self.set_message(MessageKind::Error, text);
    }

    /// Sets the status message to the info `text` — an engine note, `Nothing to undo`.
    pub fn info(&mut self, text: impl Into<String>) {
        self.set_message(MessageKind::Info, text);
    }

    /// Sets the status message to the warning `text` — an engine warning, an answer that holds
    /// under an assumption the user should know.
    pub fn warn(&mut self, text: impl Into<String>) {
        self.set_message(MessageKind::Warning, text);
    }

    /// Shows an engine answer's `note` and `warning` as the status message when it has one —
    /// the `warning` as a warning, else the `note` as an info (see [`Message::of_answer`]).
    pub fn show_engine_note(&mut self, note: Option<String>, warning: Option<String>) {
        if let Some(message) = Message::of_answer(note, warning) {
            self.set_message(message.kind, message.text);
        }
    }

    /// Sets the status message to `text` with the kind `kind`.
    pub(crate) fn set_message(&mut self, kind: MessageKind, text: impl Into<String>) {
        self.message = Some(Message {
            text: text.into(),
            kind,
        });
    }

    /// The highlighted entry's position (`n` of `#n`), if any.
    pub fn highlighted_position(&self) -> Option<usize> {
        self.highlight.and_then(|id| self.session.position_of(id))
    }

    /// The focused link index of the highlighted comment: [`AppState::link`]'s index while its
    /// entry is the highlighted one, and 0 otherwise, so a comment starts from its first link.
    pub fn link_focus(&self) -> usize {
        match self.link {
            Some((id, index)) if Some(id) == self.highlight => index,
            _ => 0,
        }
    }

    /// The status line's text: the message if there is one, else in Plot mode the cross (see
    /// `Self::plot_status`), else the highlighted entry's origin with the commands' display
    /// names ([`Registry::display_name`]: `typed`, `Simplify(#3)`), else empty.
    pub fn status_text(&self, registry: &Registry) -> String {
        if let Some(message) = &self.message {
            return message.text.clone();
        }
        if self.mode == Mode::Plot {
            return self.plot_status();
        }
        self.highlight
            .and_then(|id| {
                self.session
                    .origin_text_in(id, &self.tr("msg-typed", "typed"), |c| {
                        registry.display_name(c).to_string()
                    })
            })
            .unwrap_or_default()
    }

    /// The status line's text in Plot mode:
    /// while tracing, the prefix `Tracing #n  ` — `n` the current curve's source entry's
    /// position, or `Tracing  ` when the curve has no source — then the cross:
    /// `Cross x: {x} y: {y}`.
    fn plot_status(&self) -> String {
        let mut text = String::new();
        if self.plot.trace {
            let source = self
                .session
                .curves()
                .get(self.plot.current)
                .and_then(|curve| curve.source);
            match source.and_then(|id| self.session.position_of(id)) {
                Some(position) => text.push_str(&format!("Tracing #{position}  ")),
                None => text.push_str("Tracing  "),
            }
        }
        text.push_str(&format!(
            "Cross x: {} y: {}",
            sig4(self.plot.cross[0]),
            sig4(self.plot.cross[1])
        ));
        text
    }

    /// Appends `expr` as a new entry, in the form a saved session reads it back (see
    /// [`as_reloaded`]); nothing is appended when the parser refuses it. Typed lines and command
    /// results come through here, so a saved session loads again.
    pub(crate) fn append_reloaded(
        &mut self,
        expr: Expr,
        input: Option<String>,
        provenance: Provenance,
    ) -> Result<EntryId, ParseErrorKind> {
        Ok(self.session.append(as_reloaded(&expr)?, input, provenance))
    }

    /// Appends `expr` as the result of the command `command` run on `inputs` and highlights the
    /// new entry: no input, provenance `Command { command, inputs, selection, args, settings }`,
    /// where `selection` is the selected part of the input the command ran on (`None` for the
    /// whole entry) and `settings` is the session settings the command ran with, recorded in the
    /// provenance. Returns the appended entry's id (see [`AppState::append_reloaded`]).
    pub(crate) fn append_command(
        &mut self,
        expr: Expr,
        command: &CommandId,
        inputs: Vec<EntryId>,
        args: BTreeMap<String, ArgValue>,
        selection: Option<Path>,
        settings: SessionSettings,
    ) -> Result<EntryId, ParseErrorKind> {
        let provenance = Provenance::Command {
            command: command.to_string(),
            inputs,
            selection,
            args,
            settings,
        };
        let id = self.append_reloaded(expr, None, provenance)?;
        self.highlight = Some(id);
        Ok(id)
    }
}

/// `x` with 4 significant digits and the trailing zeros trimmed: 1 → `1`, −0.125 → `-0.125`,
/// 1/3 → `0.3333`, 4 → `4`, 1.0404 → `1.04`.
fn sig4(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    let exponent = x.abs().log10().floor() as i32;
    let decimals = (3 - exponent).max(0) as usize;
    let mut text = format!("{:.*}", decimals, x);
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    text
}
