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
    /// Cancel the running engine job (ADR 0027 §12); the runtime sets its cancel token, and the
    /// engine answers with [`crate::Action::EngineDone`] and `EngineError::Cancelled`.
    CancelEngine(JobId),
    /// Insert this text at the caret of the author line or the focused form field — the app's
    /// text widget owns the caret (ADR 0027 consequences; F3/F4).
    InsertText(String),
    /// Put this text on the clipboard (Edit ▸ Copy as text / LaTeX; implementation-plan P6.4;
    /// ADR 0027 §4; interaction.md §4).
    CopyText(String),
    /// Close the app window (File ▸ Quit; implementation-plan P6.4; ADR 0027 §4;
    /// interaction.md §4).
    Quit,
    /// Show a native file dialog (ADR 0029 §1); the runtime answers with
    /// [`crate::Action::FileChosen`] (implementation-plan P8.1c).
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
    /// Store this recent-file list (`recent.toml`, ADR 0029 §8).
    SaveRecent(Vec<PathBuf>),
    /// Save these preferences (`preferences.toml`) and apply the math font and size
    /// (implementation-plan P8.2c; ADR 0029 §9).
    SavePreferences(crate::prefs::Preferences),
    /// Write the plot to `path` in `format` (implementation-plan P8.4b; ADR 0029 §13–§14); the
    /// runtime answers with [`crate::Action::FileWritten`] or [`crate::Action::FileFailed`],
    /// purpose `ExportPlot`.
    /// Put the plot pane's picture on the clipboard (Edit ▸ Copy plot as image;
    /// implementation-plan P8.5; ADR 0029 §4, §14).
    CopyPlotImage,
    /// Scroll the help pane (implementation-plan P9.1a): `help.line_up`/`help.line_down`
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
}
