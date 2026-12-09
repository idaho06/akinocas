//! The app state `update()` changes (architecture rule 3; ADR 0026 §5): egui-free, so the whole
//! app logic is unit-tested. Also the shared helpers for a command's result: appending it with
//! its recorded arguments, and building those arguments.

use std::collections::BTreeMap;
use std::path::PathBuf;

use acas_expr::{Expr, Path};
use acas_session::{ArgValue, EntryId, Provenance, Session};

use crate::form::FormState;
use crate::palette::PaletteState;
use crate::plot::PlotState;
use crate::prefs::Preferences;
use crate::registry::Registry;
use crate::run::Pending;
use crate::spec::{CommandId, Mode};
use crate::status::{Message, MessageKind};

/// The smallest zoom step of the math size (implementation-plan P6.4; ADR 0027 §4;
/// interaction.md §4): [`AppState::zoom`] is clamped to `ZOOM_MIN..=ZOOM_MAX`.
pub const ZOOM_MIN: i32 = -4;

/// The largest zoom step of the math size (implementation-plan P6.4; ADR 0027 §4;
/// interaction.md §4): [`AppState::zoom`] is clamped to `ZOOM_MIN..=ZOOM_MAX`.
pub const ZOOM_MAX: i32 = 8;

/// Everything the app shows and changes, apart from the widgets' own state.
#[derive(Debug, Default)]
pub struct AppState {
    /// The session: entries, settings, definitions, undo.
    pub session: Session,
    /// The current mode; the key machine reads it before each event.
    pub mode: Mode,
    /// The open command form, if any (ADR 0027 §5): while one is open the mode is Form.
    pub form: Option<FormState>,
    /// The mode the current overlay was opened from (ADR 0027 §9): `form.cancel` and a
    /// successful submit, `menu.close`, `palette.close` and `help.close` return to it;
    /// `Default` gives Home.
    pub return_mode: Mode,
    /// The `return_mode`s of the enclosing overlays, outermost first (P9.7): `enter_mode`
    /// pushes the current one when an overlay opens from another overlay (the menu bar can be
    /// clicked in Help, Palette or Form mode), `leave_mode` pops it back, so a nested overlay
    /// cannot clobber the outer one's return target.
    pub(crate) saved_return_modes: Vec<Mode>,
    /// The open command palette, if any (implementation-plan P6.5 loop b; ADR 0027 §9, §12,
    /// §16): while one is open the mode is Palette; `None` outside Palette mode.
    pub palette: Option<PaletteState>,
    /// The page the help pane shows (implementation-plan P9.1a; ADR 0031 §4): while it is
    /// `Some` the mode is Help; `None` outside Help mode.
    pub help: Option<crate::help::HelpKind>,
    /// The highlighted entry, if any.
    pub highlight: Option<EntryId>,
    /// The selected part of the highlighted entry (`Path::root()` = the whole entry); `Some`
    /// in Select mode (P6.1b) and in Author mode when entered from Select (ADR 0034), so that
    /// F3/F4 paste the selected part into the author line; `None` in every other mode.
    pub selection: Option<Path>,
    /// The author line's text; its text field edits it directly.
    pub author: String,
    /// The math size's zoom step, `ZOOM_MIN..=ZOOM_MAX`, 0 by default (implementation-plan
    /// P6.4; ADR 0027 §4; interaction.md §4): `view.zoom_in`/`view.zoom_out` step it, clamped;
    /// not an undo step. The app maps a step to the math size.
    pub zoom: i32,
    /// The plot pane's cross, size, trace and current curve (implementation-plan P7.9 loop b).
    pub plot: PlotState,
    /// The preferences (implementation-plan P8.2a; ADR 0029 §9–§10): the time limit of every
    /// engine job, the default digits of the Approximate form, the settings of a new session and
    /// whether `P` simplifies with the engine before plotting (ADR 0028 §1).
    pub prefs: Preferences,
    /// The session's file, if it was saved or opened (implementation-plan P8.1c).
    pub file: Option<PathBuf>,
    /// The session's revision when it was last saved, opened or made by New: the session is
    /// dirty when its revision differs (ADR 0029 §6).
    pub saved_revision: u64,
    /// The recent files, newest first, at most [`crate::RECENT_LIMIT`] (ADR 0029 §8); the app
    /// fills it from `recent.toml` at start-up.
    pub recent: Vec<PathBuf>,
    /// The command waiting for a save to finish (the unsaved form's `Save`).
    pub(crate) after_save: Option<crate::files::Continuation>,
    /// The revision being written by the pending session save, if any.
    pub(crate) writing: Option<u64>,
    /// The purpose of the file dialog the app has open, if any (ADR 0030 §9): while one is open
    /// a second dialog request is refused (see [`crate::files::choose_file`); the dialog's answer
    /// clears it (see [`crate::files::chosen`]).
    pub(crate) choosing: Option<crate::files::FilePurpose>,
    /// A status-line message (an error, a refusal, a note), shown until the next command; set
    /// through [`Self::error`] and [`Self::info`].
    pub message: Option<Message>,
    /// The next engine job's id; `run.rs` owns the counter (ADR 0026 §3).
    pub(crate) next_job: u64,
    /// The pending engine job, if one is running; while one is pending the app is busy and a
    /// second engine command is refused (ADR 0027 §2, amending ADR 0026 §3).
    pub(crate) pending: Option<Pending>,
}

impl AppState {
    /// An empty session in Home mode.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the session has changes not saved to its file (ADR 0029 §6): its revision
    /// differs from [`Self::saved_revision`].
    pub fn dirty(&self) -> bool {
        self.session.revision() != self.saved_revision
    }

    /// The window title (ADR 0029 §7): `AkinoCAS — <file name>`, or `AkinoCAS` with no file,
    /// followed by ` *` when [`Self::dirty`].
    pub fn title(&self) -> String {
        let file = self.file.as_ref().map_or_else(String::new, |file| {
            format!(" — {}", crate::files::file_name(file))
        });
        let dirty = if self.dirty() { " *" } else { "" };
        format!("AkinoCAS{file}{dirty}")
    }

    /// Whether an engine job is running: from its start until its answer (P6.7a; ADR 0027
    /// §2) — exactly while a job is pending.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Sets the status message to the error `text` — a refusal, an engine failure, a cancelled
    /// job (P6.3).
    pub fn error(&mut self, text: impl Into<String>) {
        self.set_message(MessageKind::Error, text);
    }

    /// Sets the status message to the info `text` — an engine note, `Nothing to undo` (P6.3).
    pub fn info(&mut self, text: impl Into<String>) {
        self.set_message(MessageKind::Info, text);
    }

    /// Sets the status message to `text` with the kind `kind`.
    fn set_message(&mut self, kind: MessageKind, text: impl Into<String>) {
        self.message = Some(Message {
            text: text.into(),
            kind,
        });
    }

    /// The highlighted entry's position (`n` of `#n`), if any.
    pub fn highlighted_position(&self) -> Option<usize> {
        self.highlight.and_then(|id| self.session.position_of(id))
    }

    /// The status line's text: the message if there is one, else in Plot mode the cross (see
    /// [`Self::plot_status`]), else the highlighted entry's origin with the registry's display
    /// names (`typed`, `Simplify(#3)`), else empty.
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
                    .origin_text(id, |c| registry.display_name(c).to_string())
            })
            .unwrap_or_default()
    }

    /// The status line's text in Plot mode (implementation-plan P7.9 loop b; ADR 0028 §13):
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

    /// Appends `expr` as the result of the command `command` run on `inputs` and highlights the
    /// new entry: no input, provenance `Command { command, inputs, selection, args, settings:
    /// the session's current }`, where `selection` is the selected part of the input the command
    /// ran on (`None` for the whole entry) (ADR 0026 §9).
    pub(crate) fn append_command(
        &mut self,
        expr: Expr,
        command: &CommandId,
        inputs: Vec<EntryId>,
        args: BTreeMap<String, ArgValue>,
        selection: Option<Path>,
    ) {
        let id = self.session.append(
            expr,
            None,
            Provenance::Command {
                command: command.to_string(),
                inputs,
                selection,
                args,
                settings: self.session.settings().clone(),
            },
        );
        self.highlight = Some(id);
    }
}

/// `x` with 4 significant digits and the trailing zeros trimmed (implementation-plan P7.9 loop
/// b; ADR 0028 §13): 1 → `1`, −0.125 → `-0.125`, 1/3 → `0.3333`, 4 → `4`, 1.0404 → `1.04`.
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
