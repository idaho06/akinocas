//! What the UI (or the effect runtime) tells `update()`.

use acas_engine::EngineResponse;

use crate::effect::JobId;
use crate::menu::Setting;
use crate::spec::CommandId;

/// One input to [`crate::update`].
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Run a command: an App command runs at once; a math command opens its form (ADR 0027
    /// §5), which `form.submit` then runs with the form's values.
    Run(CommandId),
    /// Set one of the session's settings to a value picked in a Session submenu (a Session
    /// menu's value, implementation-plan P6.4; ADR 0027 §4; interaction.md §4): one undo step,
    /// unless the value is already the current one.
    SetSetting(Setting),
    /// Edit the text of the field `usize` of the open form (ADR 0027 §7): a choice field picks
    /// the option whose letter the text is, any other field takes the text; the field's error
    /// is cleared. A no-op without an open form.
    FormEdit(usize, String),
    /// Edit the command palette's query (implementation-plan P6.5 loop b; ADR 0027 §9, §12,
    /// §16): the open palette's text field was edited to `String` — its query becomes the
    /// text and the first row is chosen again. A no-op without an open palette.
    PaletteEdit(String),
    /// An engine job finished (ADR 0026 §3).
    EngineDone(JobId, EngineResponse),
    /// An engine job could not run because there is no engine (the worker could not start);
    /// the text says why.
    EngineUnavailable(JobId, String),
}
