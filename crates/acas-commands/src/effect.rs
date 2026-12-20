//! What `update()` asks the app runtime to do; the results come back as actions.

use std::path::PathBuf;

use acas_engine::EngineRequest;

use crate::files::{FilePurpose, FileRequest};

/// An engine job's id, unique within an [`crate::AppState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub u64);

/// One thing for the runtime to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Run an engine request; the runtime answers with [`crate::Action::EngineDone`].
    RunEngine(JobId, EngineRequest),
    /// Cancel the running engine job; the runtime sets its cancel token, and the
    /// engine answers with [`crate::Action::EngineDone`] and `EngineError::Cancelled`.
    CancelEngine(JobId),
    /// Insert this text at the caret of the author line or the focused form field — the app's
    /// text widget owns the caret.
    InsertText(String),
    /// Put this text on the clipboard (Edit ▸ Copy as text / LaTeX).
    CopyText(String),
    /// Close the app window (File ▸ Quit).
    Quit,
    /// Show a native file dialog; the runtime answers with
    /// [`crate::Action::FileChosen`].
    ChooseFile(FileRequest),
    /// Write `text` to `path` atomically; the runtime answers with
    /// [`crate::Action::FileWritten`] or [`crate::Action::FileFailed`].
    WriteFile {
        /// The file to write.
        path: PathBuf,
        /// Its new contents.
        text: String,
        /// What it is written for.
        purpose: FilePurpose,
    },
    /// Read the session file at this path; the runtime answers with
    /// [`crate::Action::FileRead`] or [`crate::Action::FileFailed`].
    ReadFile(PathBuf),
    /// Store this recent-file list.
    SaveRecent(Vec<PathBuf>),
    /// Save these preferences and apply the math font and size.
    SavePreferences(crate::prefs::Preferences),
    /// Write the plot to `path` in `format`; the
    /// runtime answers with [`crate::Action::FileWritten`] or [`crate::Action::FileFailed`],
    /// purpose `ExportPlot`.
    /// Put the plot pane's picture on the clipboard (Edit ▸ Copy plot as image).
    CopyPlotImage,
    /// Scroll the help pane: `help.line_up`/`help.line_down`
    /// (`↑`/`↓`) and `help.page_up`/`help.page_down` (`PgUp`/`PgDn`). The app's scroll area
    /// owns the scroll offset.
    ScrollHelp(crate::help::HelpScroll),
    /// Write the plot to `path` in `format` (see below).
    ExportPlot {
        /// The file to write.
        path: PathBuf,
        /// SVG or PNG.
        format: crate::export::PlotFormat,
    },
    /// Write a PNG screenshot of the window's view to `path`; the runtime answers with
    /// [`crate::Action::FileWritten`] or [`crate::Action::FileFailed`], purpose `ExportView`.
    ExportView {
        /// The file to write.
        path: PathBuf,
    },
}

/// The id of the first `RunEngine` effect in `effects`, if any.
pub fn run_engine_job(effects: &[Effect]) -> Option<JobId> {
    effects.iter().find_map(|effect| match effect {
        Effect::RunEngine(job, _) => Some(*job),
        _ => None,
    })
}
