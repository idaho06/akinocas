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

use acas_session::Session;

use crate::effect::Effect;
use crate::export;
use crate::form::{self, FieldKind, FormState};
use crate::plot::PlotState;
use crate::registry::{choice, opt};
use crate::spec::{ArgKind, ChoiceOption, CommandId, CommandSpec, Mode};
use crate::state::AppState;
use crate::update::refuse_if_busy;

/// The command ids of the file commands this module runs ([`run`]).
const NEW: &str = "session.new";
/// `session.open`.
const OPEN: &str = "session.open";
/// `session.open_recent`.
const OPEN_RECENT: &str = "session.open_recent";
/// `session.save`.
const SAVE: &str = "session.save";
/// `session.save_as`.
const SAVE_AS: &str = "session.save_as";
/// `app.quit`.
const QUIT: &str = "app.quit";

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
    recent.retain(|p| p != path);
    recent.insert(0, path.to_path_buf());
    recent.truncate(RECENT_LIMIT);
}

/// The file's name for the status line and the window title: `file_name` of `path`, or the whole
/// path when it has none (a root).
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Runs a file command (`session.new`, `.open`, `.open_recent`, `.save`, `.save_as`,
/// `app.quit`); `None` for any other id.
pub(crate) fn run(state: &mut AppState, id: &str) -> Option<Vec<Effect>> {
    match id {
        SAVE => Some(save(state)),
        SAVE_AS => Some(save_as(state)),
        NEW | OPEN | OPEN_RECENT | QUIT => Some(run_protected(state, id)),
        _ => None,
    }
}

/// `Action::FileChosen(purpose, path)`: the dialog's answer; `None` when it was cancelled.
pub(crate) fn chosen(
    state: &mut AppState,
    purpose: FilePurpose,
    path: Option<PathBuf>,
) -> Vec<Effect> {
    let Some(path) = path else {
        // A cancelled dialog changes nothing but drops a waiting continuation.
        state.after_save = None;
        return Vec::new();
    };
    match purpose {
        FilePurpose::Save => write_session(state, with_acas_extension(path)),
        FilePurpose::Open => vec![Effect::ReadFile(path)],
        FilePurpose::ExportLatex => vec![Effect::WriteFile {
            path: with_tex_extension(path),
            text: export::latex_document(&state.session),
            purpose: FilePurpose::ExportLatex,
        }],
        // The plot export is a later phase (P8.4b).
        FilePurpose::ExportPlot => Vec::new(),
    }
}

/// `Action::FileWritten(purpose, path)`.
pub(crate) fn written(state: &mut AppState, purpose: FilePurpose, path: PathBuf) -> Vec<Effect> {
    match purpose {
        FilePurpose::Save => {
            state.file = Some(path.clone());
            state.saved_revision = state
                .writing
                .take()
                .unwrap_or_else(|| state.session.revision());
            remember(&mut state.recent, &path);
            state.info(format!("Saved {}", file_name(&path)));
            let mut effects = vec![Effect::SaveRecent(state.recent.clone())];
            if let Some(cont) = state.after_save.take() {
                effects.extend(continue_with(state, cont));
            }
            effects
        }
        FilePurpose::ExportLatex => {
            state.info(format!("Exported {}", file_name(&path)));
            Vec::new()
        }
        _ => Vec::new(),
    }
}

/// `Action::FileRead(path, text)`.
pub(crate) fn read(state: &mut AppState, path: PathBuf, text: &str) -> Vec<Effect> {
    match Session::from_json(text) {
        Ok(session) => {
            state.session.replace_all(session);
            state.file = Some(path.clone());
            state.saved_revision = state.session.revision();
            state.highlight = None;
            state.selection = None;
            state.mode = Mode::Home;
            state.plot = PlotState {
                pane: state.plot.pane,
                ..Default::default()
            };
            remember(&mut state.recent, &path);
            state.info(format!("Opened {}", file_name(&path)));
            vec![Effect::SaveRecent(state.recent.clone())]
        }
        Err(error) => {
            state.error(format!("Open: {error}"));
            Vec::new()
        }
    }
}

/// `Action::FileFailed(purpose, path, message)`.
pub(crate) fn failed(
    state: &mut AppState,
    purpose: FilePurpose,
    path: PathBuf,
    message: &str,
) -> Vec<Effect> {
    match purpose {
        FilePurpose::Save => {
            state.error(format!("Save: {message}"));
            state.after_save = None;
            state.writing = None;
            Vec::new()
        }
        FilePurpose::Open => {
            state.error(format!("Open: {message}"));
            match state.recent.iter().position(|p| *p == path) {
                Some(index) => {
                    state.recent.remove(index);
                    vec![Effect::SaveRecent(state.recent.clone())]
                }
                None => Vec::new(),
            }
        }
        FilePurpose::ExportLatex => {
            state.error(format!("Export LaTeX: {message}"));
            Vec::new()
        }
        FilePurpose::ExportPlot => {
            state.error(format!("Export plot: {message}"));
            Vec::new()
        }
    }
}

/// `Action::CloseRequested`: the window's close button, as `app.quit`.
pub(crate) fn close_requested(state: &mut AppState) -> Vec<Effect> {
    run_protected(state, QUIT)
}

/// `form.submit` of the unsaved form or the recent form; `None` when `form` is neither.
pub(crate) fn submit(
    state: &mut AppState,
    spec: &CommandSpec,
    form: &FormState,
) -> Option<Vec<Effect>> {
    let id = spec.id.as_str();
    if !matches!(id, NEW | OPEN | OPEN_RECENT | QUIT) {
        return None;
    }
    // `session.open_recent` opens two forms: the unsaved one (an `answer` field) and the recent
    // list (a `file` field).
    if id == OPEN_RECENT && form.fields.iter().any(|field| field.name == "file") {
        return Some(submit_recent(state, form));
    }
    Some(submit_unsaved(state, id, form))
}

// ---------------------------------------------------------------- the commands

/// New, Open, Open recent and Quit (and `CloseRequested`, as `app.quit`): refused while a job
/// runs (ADR 0029 §11), and while the session is dirty they open the unsaved form instead
/// (ADR 0029 §3); otherwise the command continues at once.
fn run_protected(state: &mut AppState, id: &str) -> Vec<Effect> {
    if refuse_if_busy(state) {
        return Vec::new();
    }
    if state.dirty() {
        unsaved_form(state, id);
        return Vec::new();
    }
    continue_with(state, continuation_of(id))
}

/// The continuation a command id waits for after the unsaved form's `Save`.
fn continuation_of(id: &str) -> Continuation {
    match id {
        NEW => Continuation::New,
        OPEN => Continuation::Open,
        OPEN_RECENT => Continuation::OpenRecent,
        _ => Continuation::Quit,
    }
}

/// Continues a command after its unsaved form answered `Discard`, or after the save it asked for
/// finished ([`written`]): New replaces the session, Open asks for a file, Open recent opens the
/// recent form, Quit quits.
fn continue_with(state: &mut AppState, cont: Continuation) -> Vec<Effect> {
    match cont {
        Continuation::New => {
            state.session.replace_all(state.prefs.new_session());
            state.file = None;
            state.saved_revision = state.session.revision();
            state.highlight = None;
            state.selection = None;
            state.plot = PlotState {
                pane: state.plot.pane,
                ..Default::default()
            };
            Vec::new()
        }
        Continuation::Open => vec![Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::Open,
            suggested: None,
        })],
        Continuation::OpenRecent => open_recent(state),
        Continuation::Quit => vec![Effect::Quit],
    }
}

/// `session.save`: writes to `file`; with no file it acts as Save as.
fn save(state: &mut AppState) -> Vec<Effect> {
    match state.file.clone() {
        Some(path) => write_session(state, path),
        None => save_as(state),
    }
}

/// `session.save_as`: asks for a file, suggesting the current one.
fn save_as(state: &mut AppState) -> Vec<Effect> {
    vec![Effect::ChooseFile(FileRequest {
        purpose: FilePurpose::Save,
        suggested: state.file.clone(),
    })]
}

/// Asks the runtime to write the session's JSON to `path`, remembering the revision being
/// written (so an edit during the write stays dirty).
fn write_session(state: &mut AppState, path: PathBuf) -> Vec<Effect> {
    state.writing = Some(state.session.revision());
    vec![Effect::WriteFile {
        path,
        text: state.session.to_json(),
        purpose: FilePurpose::Save,
    }]
}

/// A save path with no extension gets `.acas`.
fn with_acas_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension("acas")
    }
}

/// A LaTeX export path with no extension gets `.tex`.
fn with_tex_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension("tex")
    }
}

// ---------------------------------------------------------------- the forms

/// Opens the unsaved-changes form (ADR 0029 §3) for the command `command`: one choice field
/// `answer`, labelled `Unsaved changes`, with Save, Discard and Cancel, Save by default.
fn unsaved_form(state: &mut AppState, command: &str) {
    let options = vec![
        opt("Save", 's', None),
        opt("Discard", 'd', None),
        opt("Cancel", 'c', None),
    ];
    form::open_fields(
        state,
        CommandId::new(command),
        vec![form::field(
            "answer",
            "Unsaved changes",
            FieldKind::Arg(choice(options, "Save")),
            "Save",
        )],
    );
}

/// Opens the recent-files form: one choice field `file`, labelled `File`, one option per recent
/// path (letters `1`–`9` then `0`), the first by default; with no recent file it says
/// `No recent files` instead.
fn open_recent(state: &mut AppState) -> Vec<Effect> {
    if state.recent.is_empty() {
        state.info("No recent files");
        return Vec::new();
    }
    let options: Vec<ChoiceOption> = state
        .recent
        .iter()
        .take(RECENT_LIMIT)
        .enumerate()
        .map(|(index, path)| opt(&path.display().to_string(), option_letter(index), None))
        .collect();
    let text = state.recent[0].display().to_string();
    form::open_fields(
        state,
        CommandId::new(OPEN_RECENT),
        vec![form::field(
            "file",
            "File",
            FieldKind::Arg(choice(options, &text)),
            text,
        )],
    );
    Vec::new()
}

/// The letter of the recent form's option `index`: `1`–`9` then `0`.
fn option_letter(index: usize) -> char {
    if index < 9 {
        char::from(b'1' + index as u8)
    } else {
        '0'
    }
}

/// `form.submit` of the unsaved form: `Discard` continues at once, `Cancel` does nothing, `Save`
/// saves as [`save`] does and the command continues after the write ([`written`]).
fn submit_unsaved(state: &mut AppState, id: &str, form: &FormState) -> Vec<Effect> {
    let answer = form
        .fields
        .iter()
        .find(|field| field.name == "answer")
        .map(|field| field.text.as_str())
        .unwrap_or_default();
    let cont = continuation_of(id);
    form::close(state);
    match answer {
        "Discard" => continue_with(state, cont),
        "Save" => {
            state.after_save = Some(cont);
            save(state)
        }
        _ => Vec::new(),
    }
}

/// `form.submit` of the recent form: reads the chosen path and asks to read it.
fn submit_recent(state: &mut AppState, form: &FormState) -> Vec<Effect> {
    let mut chosen = None;
    if let Some(field) = form.fields.first()
        && let FieldKind::Arg(ArgKind::Choice { options, .. }) = &field.kind
        && let Some(index) = options.iter().position(|option| option.label == field.text)
    {
        chosen = state.recent.get(index).cloned();
    }
    form::close(state);
    chosen.map_or_else(Vec::new, |path| vec![Effect::ReadFile(path)])
}
