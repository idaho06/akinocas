//! What `update()` asks the app runtime to do; the results come back as actions.

use acas_engine::EngineRequest;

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
}
