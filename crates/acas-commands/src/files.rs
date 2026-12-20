//! The file commands: New, Open, Open recent, Save, Save as and Quit, with the unsaved-changes
//! form and the recent-file list. `update()` stays pure: it asks the runtime to choose, write
//! or read a file through effects, and the runtime answers with actions.
//!
//! Rules:
//! - **Dirty** ([`AppState::dirty`]): the session's revision differs from `saved_revision`, the
//!   revision it had when it was last saved, opened or made by New. A fresh [`AppState`] is not
//!   dirty.
//! - **Busy**: New, Open, Open recent, Quit and `CloseRequested` are refused while
//!   an engine job runs, with the busy message; Save and Save as are not.
//! - **Unsaved changes**: when the session is dirty, New, Open, Open recent, Quit
//!   and `CloseRequested` open the unsaved form instead: one choice field `answer`, labelled
//!   `Unsaved changes`, with the options `Save` (s), `Discard` (d) and `Cancel` (c), `Save`
//!   by default. The form's command is the command that opened it (`app.quit` for
//!   `CloseRequested`). Its submit: `Discard` continues at once; `Cancel` closes the form and
//!   does nothing; `Save` closes the form and saves as `session.save` does, and the command
//!   continues after `FileWritten` — not after a cancelled dialog or a failed write.
//! - **Continuing** a command: New replaces the session with `prefs.new_session()` (the undo
//!   history is cleared), clears the file, marks it saved, closes every overlay, and resets the
//!   highlight, the selection and the plot state; Open asks for a file (`ChooseFile(Open)`);
//!   Open recent opens the recent form; Quit returns [`Effect::Quit`].
//! - **Save** writes to `file` (`WriteFile { purpose: Save }`, the session's JSON); with no file
//!   it acts as Save as. **Save as** asks for a file (`ChooseFile(Save)`, suggesting `file`).
//!   A chosen path with no extension gets `.acas`. `FileWritten(Save, path)` sets `file`, marks
//!   saved the revision the session had when the write was asked for, remembers the path, says
//!   `Saved <name>` and emits `SaveRecent`.
//! - **Open**: `FileChosen(Open, path)` → `ReadFile(path)`. `FileRead(path, text)` parses the
//!   JSON: on success the session is replaced (`replace_all`, the undo history is cleared),
//!   `file` is set, the new revision is marked saved, every overlay is closed and the
//!   highlight, selection and plot state are reset, the path is remembered, `Opened <name>`
//!   is said and `SaveRecent` emitted; on a parse error
//!   `Open: <error>` is said and nothing changes. A file whose plot view is not usable
//!   ([`PlotView::is_usable`]) opens with the default view instead, and the message says
//!   `Opened <name> (plot view reset)`.
//! - **Open recent** opens the recent form: one choice field `file`, labelled `File`, one
//!   option per recent path (its full text, letters `1`–`9` then `0`), the first by default.
//!   With no recent file it says `No recent files`. Its submit reads the chosen path.
//! - **Failures**: `FileFailed(Save, …, msg)` says `Save: <msg>` and drops a waiting
//!   continuation; `FileFailed(Open, path, msg)` says `Open: <msg>` and, when `path` is in the
//!   recent list, removes it and emits `SaveRecent`. A cancelled dialog (`FileChosen(_, None)`)
//!   changes nothing but drops a waiting continuation.
//! - **Recent list** ([`remember`]): newest first, no duplicates, at most [`RECENT_LIMIT`].
//! - **One dialog at a time**: every `ChooseFile` goes through `choose_file`,
//!   which refuses a second request while a dialog is open (`AppState::choosing`) with
//!   `A file dialog is already open`; the dialog's answer clears it (`chosen`), whatever the
//!   answer, so a refused command never leaves a continuation behind.

use std::path::{Path, PathBuf};

use acas_session::{PlotView, Session};

use crate::demo::DemoStatus;
use crate::effect::Effect;
use crate::export;
use crate::form::{self, FormState};
use crate::plot::PlotState;
use crate::registry::opt;
use crate::spec::{ChoiceOption, CommandId, Mode};
use crate::state::AppState;
use crate::update::{leave_overlays, refuse_if_busy};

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

/// The most recent files kept.
pub const RECENT_LIMIT: usize = 10;

/// What a file is chosen, written or read for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilePurpose {
    /// Opening a session (`*.acas`).
    Open,
    /// Saving the session (`*.acas`).
    Save,
    /// Exporting the session as LaTeX (`*.tex`).
    ExportLatex,
    /// Exporting the plot as SVG or PNG.
    ExportPlot,
    /// Exporting the window's view as a PNG image.
    ExportView,
}

impl FilePurpose {
    /// The purpose's name in messages: `Save: …`, `Open: …`, `Export LaTeX: …`, `Export plot: …`.
    pub fn label(self) -> &'static str {
        match self {
            FilePurpose::Save => "Save",
            FilePurpose::Open => "Open",
            FilePurpose::ExportLatex => "Export LaTeX",
            FilePurpose::ExportPlot => "Export plot",
            FilePurpose::ExportView => "Export view",
        }
    }

    /// The extension a chosen path with none gets, and that a suggestion uses: `acas`, `tex` or
    /// `svg` (a plot export's default).
    pub fn extension(self) -> &'static str {
        match self {
            FilePurpose::Open | FilePurpose::Save => "acas",
            FilePurpose::ExportLatex => "tex",
            FilePurpose::ExportPlot => "svg",
            FilePurpose::ExportView => "png",
        }
    }
}

/// A request to choose a file in a native dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRequest {
    /// What the file is for: the dialog's kind (open or save) and its filter.
    pub purpose: FilePurpose,
    /// The file the dialog starts with, if any (the current file when there is one).
    pub suggested: Option<PathBuf>,
}

/// Asks the runtime to open a file dialog for `request`: returns [`Effect::ChooseFile`] and
/// remembers the purpose in [`AppState::choosing`]. Only one dialog can be open at a time:
/// while one is, a second request is refused with `A file dialog is already open`
/// and no effect — so a refused command leaves nothing waiting for the open dialog's answer.
pub(crate) fn choose_file(state: &mut AppState, request: FileRequest) -> Vec<Effect> {
    if state.choosing.is_some() {
        state.error("A file dialog is already open");
        return Vec::new();
    }
    state.choosing = Some(request.purpose);
    vec![Effect::ChooseFile(request)]
}

/// Asks for a file for `purpose`, suggesting the path the dialog starts with — the session's
/// file for a save, with the purpose's extension for an export, none for an open — through
/// [`choose_file`], so only one dialog is open at a time.
pub(crate) fn choose(state: &mut AppState, purpose: FilePurpose) -> Vec<Effect> {
    let suggested = match purpose {
        FilePurpose::Open => None,
        FilePurpose::Save => state.file.clone(),
        FilePurpose::ExportLatex | FilePurpose::ExportPlot | FilePurpose::ExportView => state
            .file
            .as_ref()
            .map(|file| file.with_extension(purpose.extension())),
    };
    choose_file(state, FileRequest { purpose, suggested })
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
/// `app.quit`).
pub(crate) fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    match id {
        SAVE => save(state),
        SAVE_AS => save_as(state),
        _ => run_protected(state, id),
    }
}

/// `Action::FileChosen(purpose, path)`: the dialog's answer; `None` when it was cancelled. The
/// open dialog is closed first, whatever the answer: [`AppState::choosing`] is
/// cleared, so the next command may open a dialog again.
pub(crate) fn chosen(
    state: &mut AppState,
    purpose: FilePurpose,
    path: Option<PathBuf>,
) -> Vec<Effect> {
    state.choosing = None;
    let Some(path) = path else {
        // A cancelled dialog changes nothing but drops a waiting continuation.
        state.after_save = None;
        return Vec::new();
    };
    match purpose {
        FilePurpose::Save => write_session(state, with_default_extension(path, purpose)),
        FilePurpose::Open => vec![Effect::ReadFile(path)],
        FilePurpose::ExportLatex => vec![Effect::WriteFile {
            path: with_default_extension(path, purpose),
            text: export::latex_document(&state.session),
            purpose: FilePurpose::ExportLatex,
        }],
        FilePurpose::ExportPlot => export::plot_chosen(state, path),
        FilePurpose::ExportView => export::view_chosen(state, path),
    }
}

/// `Action::FileWritten(purpose, path)`.
/// A session save with a write pending ([`AppState::writing`]) marks the written revision saved
/// and continues a waiting command; a save result with no write pending is ignored, the session
/// having been replaced. An export only says `Exported <name>` (nothing is ever written for
/// `Open`).
pub(crate) fn written(state: &mut AppState, purpose: FilePurpose, path: PathBuf) -> Vec<Effect> {
    if purpose != FilePurpose::Save {
        state.info(format!("Exported {}", file_name(&path)));
        return Vec::new();
    }
    let Some(revision) = state.writing.take() else {
        return Vec::new();
    };
    state.file = Some(path.clone());
    state.saved_revision = revision;
    remember(&mut state.recent, &path);
    state.info(format!("Saved {}", file_name(&path)));
    let mut effects = vec![Effect::SaveRecent(state.recent.clone())];
    if let Some(cont) = state.after_save.take() {
        effects.extend(continue_with(state, cont));
    }
    effects
}

/// `Action::FileRead(path, text)`: the session's JSON parsed and installed as [`install`]
/// does; `read` adds the status message, built from whether the plot view was reset:
/// `Opened <name>`, or `Opened <name> (plot view reset)` when the file's plot view was not
/// usable ([`PlotView::is_usable`]) and was reset to the default view. On a parse error it
/// says `Open: <error>` and changes nothing.
pub(crate) fn read(state: &mut AppState, path: PathBuf, text: &str) -> Vec<Effect> {
    match Session::from_json(text) {
        Ok(session) => {
            let view_reset = install(state, session, path.clone());
            let mut message = format!("Opened {}", file_name(&path));
            if view_reset {
                message.push_str(" (plot view reset)");
            }
            state.info(message);
            vec![Effect::SaveRecent(state.recent.clone())]
        }
        Err(error) => {
            state.error(format!("Open: {error}"));
            Vec::new()
        }
    }
}

/// Installs `session` opened from `path`, as the window's Open does once the file is parsed:
/// replaces the session (`replace_all`, which clears the undo history), sets `file`, goes to
/// [`Mode::Home`], closes every overlay and resets the highlight, the selection and the plot
/// state ([`reset_view`]), and remembers `path` in the recent list. A plot view that is not
/// usable ([`PlotView::is_usable`]) is reset to the default view, and `true` is returned to
/// say the caller's message should mention it. The revision the session ends with — the
/// plot-view reset included — is marked saved.
pub(crate) fn install(state: &mut AppState, session: Session, path: PathBuf) -> bool {
    state.session.replace_all(session);
    state.file = Some(path.clone());
    state.mode = Mode::Home;
    reset_view(state);
    remember(&mut state.recent, &path);
    let view_reset = !state.session.plot_view().is_usable();
    if view_reset {
        state.session.set_plot_view(PlotView::default());
    }
    state.saved_revision = state.session.revision();
    view_reset
}

/// `Action::FileFailed(purpose, path, message)`.
pub(crate) fn failed(
    state: &mut AppState,
    purpose: FilePurpose,
    path: PathBuf,
    message: &str,
) -> Vec<Effect> {
    state.error(format!("{}: {message}", purpose.label()));
    match purpose {
        FilePurpose::Save => {
            state.after_save = None;
            state.writing = None;
            Vec::new()
        }
        FilePurpose::Open => match state.recent.iter().position(|p| *p == path) {
            Some(index) => {
                state.recent.remove(index);
                vec![Effect::SaveRecent(state.recent.clone())]
            }
            None => Vec::new(),
        },
        FilePurpose::ExportLatex | FilePurpose::ExportPlot | FilePurpose::ExportView => Vec::new(),
    }
}

/// `Action::CloseRequested`: the window's close button, as `app.quit`.
pub(crate) fn close_requested(state: &mut AppState) -> Vec<Effect> {
    run_protected(state, QUIT)
}

/// `form.submit` of the unsaved form or the recent form of the command `id` (`session.new`,
/// `.open`, `.open_recent` or `app.quit`).
pub(crate) fn submit(state: &mut AppState, id: &str, form: &FormState) -> Vec<Effect> {
    // `session.open_recent` opens two forms: the unsaved one (an `answer` field) and the recent
    // list (a `file` field).
    if id == OPEN_RECENT && form.fields.iter().any(|field| field.name == "file") {
        return submit_recent(state, form);
    }
    submit_unsaved(state, id, form)
}

// ---------------------------------------------------------------- the commands

/// New, Open, Open recent and Quit (and `CloseRequested`, as `app.quit`): refused while a job
/// runs, and while the session is dirty they open the unsaved form instead; otherwise the
/// command continues at once.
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
/// finished ([`written`]): New starts a new session ([`new_session`]), Open asks for a file,
/// Open recent opens the recent form, Quit quits.
fn continue_with(state: &mut AppState, cont: Continuation) -> Vec<Effect> {
    match cont {
        Continuation::New => {
            new_session(state);
            Vec::new()
        }
        Continuation::Open => choose(state, FilePurpose::Open),
        Continuation::OpenRecent => open_recent(state),
        Continuation::Quit => vec![Effect::Quit],
    }
}

/// Starts a new session, as the New command does: replaces the session with
/// `prefs.new_session()` (`replace_all`, which clears the undo history), clears the file, marks
/// the new revision saved, closes every overlay and resets the highlight, the selection and
/// the plot state ([`reset_view`]).
pub(crate) fn new_session(state: &mut AppState) {
    state.session.replace_all(state.prefs.new_session());
    state.file = None;
    state.saved_revision = state.session.revision();
    reset_view(state);
}

/// Resets the view for a replaced session: closes every overlay ([`leave_overlays`]), ends an
/// active demo with `Demo stopped`, then resets the highlight, the link focus, the selection,
/// the comment being edited and the plot state, keeping the pane's size. It also drops a
/// pending write ([`AppState::writing`]) and a waiting command ([`AppState::after_save`]). The
/// caller's own message (Open's `Opened <name>`) overwrites the demo's afterwards.
fn reset_view(state: &mut AppState) {
    leave_overlays(state);
    state.writing = None;
    state.after_save = None;
    if !matches!(state.demo, DemoStatus::Inactive) {
        state.demo = DemoStatus::Inactive;
        state.info("Demo stopped");
    }
    state.highlight = None;
    state.link = None;
    state.selection = None;
    state.editing = None;
    state.plot = PlotState {
        pane: state.plot.pane,
        ..Default::default()
    };
}

/// `session.save`: writes to `file`; with no file it acts as Save as.
fn save(state: &mut AppState) -> Vec<Effect> {
    match state.file.clone() {
        Some(path) => write_session(state, path),
        None => save_as(state),
    }
}

/// `session.save_as`: asks for a file, suggesting the current one (through [`choose`], so only
/// one dialog is open at a time).
fn save_as(state: &mut AppState) -> Vec<Effect> {
    choose(state, FilePurpose::Save)
}

/// Asks the runtime to write the session's JSON to `path`, remembering the revision being
/// written (so an edit during the write stays dirty).
fn write_session(state: &mut AppState, path: PathBuf) -> Vec<Effect> {
    let text = match state.session.to_json() {
        Ok(text) => text,
        Err(error) => {
            state.after_save = None;
            state.error(format!("{}: {error}", FilePurpose::Save.label()));
            return Vec::new();
        }
    };
    state.writing = Some(state.session.revision());
    vec![Effect::WriteFile {
        path,
        text,
        purpose: FilePurpose::Save,
    }]
}

/// A path with no extension gets the purpose's ([`FilePurpose::extension`]).
pub(crate) fn with_default_extension(path: PathBuf, purpose: FilePurpose) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension(purpose.extension())
    }
}

// ---------------------------------------------------------------- the forms

/// The unsaved form's answer labels: `Save`, `Discard`, `Cancel`.
const ANSWER_SAVE: &str = "Save";
const ANSWER_DISCARD: &str = "Discard";
const ANSWER_CANCEL: &str = "Cancel";

/// Opens the unsaved-changes form for the command `command`: one choice field
/// `answer`, labelled `Unsaved changes`, with Save, Discard and Cancel, Save by default.
fn unsaved_form(state: &mut AppState, command: &str) {
    let options = vec![
        opt(ANSWER_SAVE, 's', None),
        opt(ANSWER_DISCARD, 'd', None),
        opt(ANSWER_CANCEL, 'c', None),
    ];
    let answer = form::choice_field("answer", "Unsaved changes", options, ANSWER_SAVE);
    form::open_fields(state, CommandId::new(command), vec![answer]);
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
    let file = form::choice_field("file", "File", options, &text);
    form::open_fields(state, CommandId::new(OPEN_RECENT), vec![file]);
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
/// saves as [`save`] does and the command continues after the write ([`written`]). On `Save` the
/// continuation is remembered only when the save actually starts — written at once, or its
/// dialog opened: a save refused because a dialog is already open leaves no
/// continuation behind, so a later unrelated save cannot fire it.
fn submit_unsaved(state: &mut AppState, id: &str, form: &FormState) -> Vec<Effect> {
    let answer = form::field_text(form, "answer");
    let cont = continuation_of(id);
    form::close(state);
    match answer.as_str() {
        ANSWER_DISCARD => continue_with(state, cont),
        ANSWER_SAVE => {
            let effects = save(state);
            if !effects.is_empty() {
                state.after_save = Some(cont);
            }
            effects
        }
        _ => Vec::new(),
    }
}

/// `form.submit` of the recent form: reads the chosen path and asks to read it.
fn submit_recent(state: &mut AppState, form: &FormState) -> Vec<Effect> {
    let text = form::field_text(form, "file");
    let chosen = state
        .recent
        .iter()
        .find(|path| path.display().to_string() == text)
        .cloned();
    form::close(state);
    chosen.map_or_else(Vec::new, |path| vec![Effect::ReadFile(path)])
}
