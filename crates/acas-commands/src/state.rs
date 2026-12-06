//! The app state `update()` changes (architecture rule 3; ADR 0026 §5): egui-free, so the whole
//! app logic is unit-tested. Also the shared helpers for a command's result: appending it with
//! its recorded arguments, and building those arguments.

use std::collections::BTreeMap;

use acas_expr::{Expr, Path};
use acas_session::{ArgValue, EntryId, Provenance, Session};

use crate::registry::Registry;
use crate::run::Pending;
use crate::spec::{CommandId, Mode};

/// Everything the app shows and changes, apart from the widgets' own state.
#[derive(Debug, Default)]
pub struct AppState {
    /// The session: entries, settings, definitions, undo.
    pub session: Session,
    /// The current mode; the key machine reads it before each event.
    pub mode: Mode,
    /// The highlighted entry, if any.
    pub highlight: Option<EntryId>,
    /// The selected part of the highlighted entry in Select mode (`Path::root()` = the whole
    /// entry); `None` outside Select mode (P6.1b).
    pub selection: Option<Path>,
    /// The author line's text; its text field edits it directly.
    pub author: String,
    /// A status-line message (an error, a refusal, a note), shown until the next command.
    pub message: Option<String>,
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

    /// Whether an engine job is running: from its start until its answer (P6.7a; ADR 0027
    /// §2) — exactly while a job is pending.
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// The status line's contents (P6.3): the mode, the session's parse-relevant settings, and
    /// [`Self::status_text`] with whether it is an error.
    pub fn status_line(&self, _registry: &Registry) -> StatusLine {
        todo!("P6.3")
    }

    /// The highlighted entry's position (`n` of `#n`), if any.
    pub fn highlighted_position(&self) -> Option<usize> {
        self.highlight.and_then(|id| self.session.position_of(id))
    }

    /// The status line's text: the message if there is one, else the highlighted entry's
    /// origin with the registry's display names (`typed`, `Simplify(#3)`), else empty.
    pub fn status_text(&self, registry: &Registry) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        self.highlight
            .and_then(|id| {
                self.session
                    .origin_text(id, |c| registry.display_name(c).to_string())
            })
            .unwrap_or_default()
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

/// What the status line shows (P6.3; interaction.md §1), apart from the app's own time part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusLine {
    /// The mode, upper case: `HOME`, `AUTHOR`, `SELECT`, `PLOT`, `FORM`, `MENU`.
    pub mode: String,
    /// The parse-relevant settings: `char · normal · real · rad`.
    pub settings: String,
    /// The message, or else the highlighted entry's origin (see [`AppState::status_text`]).
    pub text: String,
    /// Whether `text` is an error (a refusal, an engine error, a cancelled job).
    pub error: bool,
}
