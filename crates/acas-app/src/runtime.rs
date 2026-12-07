//! The effect runtime (ADR 0026 §3, as amended by ADR 0027 §2; implementation-plan P6.7b,
//! P8.1d): applies an [`Action`] with `update()` and runs the effects it returns, in order,
//! until none are left. Engine jobs do NOT run here — [`Effect::RunEngine`] sends the job to
//! the engine thread (the engine answers on a later frame with [`Action::EngineDone`] or
//! [`Action::EngineUnavailable`], fed back through this same dispatch), and
//! [`Effect::CancelEngine`] sets the job's cancel token. [`Effect::WriteFile`] and
//! [`Effect::ReadFile`] do run here — they are plain file I/O, answered at once with
//! [`Action::FileWritten`]/[`Action::FileFailed`] and [`Action::FileRead`]/[`Action::FileFailed`].
//! The remaining effects — [`AppEffect`]: [`Effect::InsertText`], [`Effect::CopyText`],
//! [`Effect::Quit`], [`Effect::ChooseFile`], [`Effect::SaveRecent`], [`Effect::SavePreferences`],
//! [`Effect::ExportPlot`] and [`Effect::CopyPlotImage`] — are returned to the caller: the app's
//! text widgets own the caret, the clipboard and the window are the app's, the file dialog, the
//! recent-file list and the preferences file are the app's too, and the plot's pictures are the
//! app's (a screenshot needs a real window; P6.2c, P6.4, P8.1d, P8.2c, P8.4b, P8.5;
//! interaction.md §4, §5).

use std::collections::VecDeque;
use std::path::PathBuf;

use acas_commands::{
    Action, AppState, Effect, FilePurpose, FileRequest, Preferences, Registry, update,
};

use crate::engine_host::EngineHost;

/// One effect the runtime leaves to the app itself: the engine and file effects run here, these
/// come back to the caller in order (implementation-plan P6.4, P8.1d; ADR 0027 §4; ADR 0029 §1,
/// §8; interaction.md §4, §5).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AppEffect {
    /// Insert this text at the caret of the author line or the focused form field — the app's
    /// text widget owns the caret (ADR 0027 consequences; F3/F4).
    InsertText(String),
    /// Put this text on the clipboard (Edit ▸ Copy as text / LaTeX).
    CopyText(String),
    /// Close the app window (File ▸ Quit).
    Quit,
    /// Show a native file dialog for this request; the app answers with
    /// [`Action::FileChosen`] (ADR 0029 §1).
    ChooseFile(FileRequest),
    /// Store this recent-file list in the config directory (`recent.toml`, ADR 0029 §8).
    SaveRecent(Vec<PathBuf>),
    /// Save these preferences in the config directory (`preferences.toml`) and apply the math
    /// font and size (implementation-plan P8.2c; ADR 0029 §9).
    SavePreferences(Preferences),
    /// Write the plot to `path` in `format` (File ▸ Export plot as SVG/PNG…; implementation-plan
    /// P8.4b; ADR 0029 §13–§14): the app samples the curves into an SVG, or takes a screenshot
    /// for a PNG, and answers with [`Action::FileWritten`] or [`Action::FileFailed`], purpose
    /// [`FilePurpose::ExportPlot`].
    ExportPlot {
        /// The file to write.
        path: PathBuf,
        /// SVG or PNG.
        format: acas_commands::export::PlotFormat,
    },
    /// Put the plot pane's picture on the clipboard (Edit ▸ Copy plot as image;
    /// implementation-plan P8.5; ADR 0029 §4, §14): the app takes a screenshot, crops it to the
    /// pane and hands it to the clipboard.
    CopyPlotImage,
}

/// Applies `action` to `state` and runs the effects it returns, in order, until none are
/// left. Each [`Effect::RunEngine`] is submitted to `host` — which records the request and
/// times it on its clock — and answered later, as another action through this dispatch; when
/// the host is gone, the job is answered [`Action::EngineUnavailable`] at once. Each
/// [`Effect::CancelEngine`] sets that job's cancel token on the host. Each
/// [`Effect::WriteFile`] is written atomically and answered at once with
/// [`Action::FileWritten`] or [`Action::FileFailed`], each [`Effect::ReadFile`] read and
/// answered with [`Action::FileRead`] or [`Action::FileFailed`]. Returns the effects the app
/// itself runs: every [`Effect::InsertText`]'s text (the form panel (P6.2c) and the author
/// line's text widget own the caret, so inserting at it is the app's, not this loop's —
/// interaction.md §5), every [`Effect::CopyText`]'s text for the clipboard,
/// [`Effect::Quit`] to close the window, and the file effects [`Effect::ChooseFile`] and
/// [`Effect::SaveRecent`] for the app's dialog and config directory, and
/// [`Effect::SavePreferences`] for the app to write `preferences.toml` and apply the math font
/// and size (implementation-plan P8.2c; ADR 0029 §9), and [`Effect::ExportPlot`] with
/// [`Effect::CopyPlotImage`] for the app to write the plot's picture — an SVG of its curves, or
/// a screenshot cropped to the pane — and answer `FileWritten`/`FileFailed` (implementation-plan
/// P8.4b, P8.5; ADR 0029 §13–§14).
pub(crate) fn dispatch(
    state: &mut AppState,
    registry: &Registry,
    host: &mut EngineHost,
    action: Action,
) -> Vec<AppEffect> {
    let mut app_effects = Vec::new();
    let mut queue = VecDeque::from(update(state, registry, action));
    while let Some(effect) = queue.pop_front() {
        match effect {
            Effect::RunEngine(job, request) => {
                if let Err(reason) = host.submit(job, request) {
                    queue.extend(update(
                        state,
                        registry,
                        Action::EngineUnavailable(job, reason),
                    ));
                }
            }
            Effect::CancelEngine(job) => host.cancel(job),
            Effect::InsertText(text) => app_effects.push(AppEffect::InsertText(text)),
            Effect::CopyText(text) => app_effects.push(AppEffect::CopyText(text)),
            Effect::Quit => app_effects.push(AppEffect::Quit),
            Effect::WriteFile {
                path,
                text,
                purpose,
            } => {
                let answer = match acas_session::write_atomic(&path, text.as_bytes()) {
                    Ok(()) => Action::FileWritten(purpose, path),
                    Err(error) => Action::FileFailed(purpose, path, error.to_string()),
                };
                queue.extend(update(state, registry, answer));
            }
            Effect::ReadFile(path) => {
                let answer = match std::fs::read_to_string(&path) {
                    Ok(text) => Action::FileRead(path, text),
                    Err(error) => Action::FileFailed(FilePurpose::Open, path, error.to_string()),
                };
                queue.extend(update(state, registry, answer));
            }
            Effect::ChooseFile(request) => app_effects.push(AppEffect::ChooseFile(request)),
            Effect::SaveRecent(recent) => app_effects.push(AppEffect::SaveRecent(recent)),
            Effect::SavePreferences(prefs) => app_effects.push(AppEffect::SavePreferences(prefs)),
            Effect::ExportPlot { path, format } => {
                app_effects.push(AppEffect::ExportPlot { path, format })
            }
            Effect::CopyPlotImage => app_effects.push(AppEffect::CopyPlotImage),
        }
    }
    app_effects
}
