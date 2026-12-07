//! The file commands (implementation-plan P8.1c; ADR 0029 §1, §3, §6–§8, §11): New, Open, Open
//! recent, Save, Save as and Quit, with the unsaved-changes form and the recent-file list.
//! `update()` stays pure: it asks the runtime to choose, write or read a file through effects,
//! and the runtime answers with actions.
//!
//! Rules (each pinned in `tests/files.rs`):
//! - **Dirty** ([`AppState::dirty`]): the session's revision differs from `saved_revision`, the
//!   revision it had when it was last saved, opened or made by New. A fresh [`AppState`] is not
//!   dirty.
//! - **Busy** (ADR 0029 §11): New, Open, Open recent, Quit and `CloseRequested` are refused while
//!   an engine job runs, with the busy message; Save and Save as are not.
//! - **Unsaved changes** (ADR 0029 §3): when the session is dirty, New, Open, Open recent, Quit
//!   and `CloseRequested` open the unsaved form instead: one choice field `answer`, labelled
//!   `Unsaved changes`, with the options `Save` (s), `Discard` (d) and `Cancel` (c), `Save`
//!   by default. The form's command is the command that opened it (`app.quit` for
//!   `CloseRequested`). Its submit: `Discard` continues at once; `Cancel` closes the form and
//!   does nothing; `Save` closes the form and saves as `session.save` does, and the command
//!   continues after `FileWritten` — not after a cancelled dialog or a failed write.
//! - **Continuing** a command: New replaces the session with `prefs.new_session()` (undoable),
//!   clears the file, marks it saved, and resets the highlight, the selection and the plot
//!   state; Open asks for a file (`ChooseFile(Open)`); Open recent opens the recent form; Quit
//!   returns [`Effect::Quit`].
//! - **Save** writes to `file` (`WriteFile { purpose: Save }`, the session's JSON); with no file
//!   it acts as Save as. **Save as** asks for a file (`ChooseFile(Save)`, suggesting `file`).
//!   A chosen path with no extension gets `.acas`. `FileWritten(Save, path)` sets `file`, marks
//!   saved the revision the session had when the write was asked for, remembers the path, says
//!   `Saved <name>` and emits `SaveRecent`.
//! - **Open**: `FileChosen(Open, path)` → `ReadFile(path)`. `FileRead(path, text)` parses the
//!   JSON: on success the session is replaced (`replace_all`, undoable), `file` is set, the
//!   new revision is marked saved, the highlight, selection and plot state are reset, the path
//!   is remembered, `Opened <name>` is said and `SaveRecent` emitted; on a parse error
//!   `Open: <error>` is said and nothing changes.
//! - **Open recent** opens the recent form: one choice field `file`, labelled `File`, one
//!   option per recent path (its full text, letters `1`–`9` then `0`), the first by default.
//!   With no recent file it says `No recent files`. Its submit reads the chosen path.
//! - **Failures**: `FileFailed(Save, …, msg)` says `Save: <msg>` and drops a waiting
//!   continuation; `FileFailed(Open, path, msg)` says `Open: <msg>` and, when `path` is in the
//!   recent list, removes it and emits `SaveRecent`. A cancelled dialog (`FileChosen(_, None)`)
//!   changes nothing but drops a waiting continuation.
//! - **Recent list** ([`remember`]): newest first, no duplicates, at most [`RECENT_LIMIT`].

use std::path::{Path, PathBuf};

use crate::effect::Effect;
use crate::form::FormState;
use crate::spec::CommandSpec;
use crate::state::AppState;

/// The most recent files kept (ADR 0029 §8).
pub const RECENT_LIMIT: usize = 10;

/// What a file is chosen, written or read for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilePurpose {
    /// Opening a session (`*.acas`).
    Open,
    /// Saving the session (`*.acas`).
    Save,
    /// Exporting the session as LaTeX (`*.tex`, P8.3).
    ExportLatex,
    /// Exporting the plot as SVG or PNG (P8.4b).
    ExportPlot,
}

/// A request to choose a file in a native dialog (ADR 0029 §1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRequest {
    /// What the file is for: the dialog's kind (open or save) and its filter.
    pub purpose: FilePurpose,
    /// The file the dialog starts with, if any (Derive's prompt starts with the current file,
    /// derive-reference check 35).
    pub suggested: Option<PathBuf>,
}

/// A command waiting for a save to finish (the unsaved form's `Save`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Continuation {
    /// `session.new`.
    New,
    /// `session.open`.
    Open,
    /// `session.open_recent`.
    OpenRecent,
    /// `app.quit` or `CloseRequested`.
    Quit,
}

/// Puts `path` first in `recent`: an earlier copy is removed, and the list is cut to
/// [`RECENT_LIMIT`].
pub fn remember(recent: &mut Vec<PathBuf>, path: &Path) {
    let _ = (recent, path);
    todo!("P8.1c")
}

/// Runs a file command (`session.new`, `.open`, `.open_recent`, `.save`, `.save_as`,
/// `app.quit`); `None` for any other id.
pub(crate) fn run(state: &mut AppState, id: &str) -> Option<Vec<Effect>> {
    let _ = (state, id);
    todo!("P8.1c")
}

/// `Action::FileChosen(purpose, path)`: the dialog's answer; `None` when it was cancelled.
pub(crate) fn chosen(
    state: &mut AppState,
    purpose: FilePurpose,
    path: Option<PathBuf>,
) -> Vec<Effect> {
    let _ = (state, purpose, path);
    todo!("P8.1c")
}

/// `Action::FileWritten(purpose, path)`.
pub(crate) fn written(state: &mut AppState, purpose: FilePurpose, path: PathBuf) -> Vec<Effect> {
    let _ = (state, purpose, path);
    todo!("P8.1c")
}

/// `Action::FileRead(path, text)`.
pub(crate) fn read(state: &mut AppState, path: PathBuf, text: &str) -> Vec<Effect> {
    let _ = (state, path, text);
    todo!("P8.1c")
}

/// `Action::FileFailed(purpose, path, message)`.
pub(crate) fn failed(
    state: &mut AppState,
    purpose: FilePurpose,
    path: PathBuf,
    message: &str,
) -> Vec<Effect> {
    let _ = (state, purpose, path, message);
    todo!("P8.1c")
}

/// `Action::CloseRequested`: the window's close button, as `app.quit`.
pub(crate) fn close_requested(state: &mut AppState) -> Vec<Effect> {
    let _ = state;
    todo!("P8.1c")
}

/// `form.submit` of the unsaved form or the recent form; `None` when `form` is neither.
pub(crate) fn submit(
    state: &mut AppState,
    spec: &CommandSpec,
    form: &FormState,
) -> Option<Vec<Effect>> {
    let _ = (state, spec, form);
    todo!("P8.1c")
}
