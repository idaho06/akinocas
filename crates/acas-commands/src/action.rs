//! What the UI (or the effect runtime) tells `update()`.

use acas_engine::EngineResponse;

use crate::effect::JobId;
use crate::spec::CommandId;

/// One input to [`crate::update`].
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Run a command: an App command runs at once; a math command opens its form (ADR 0027
    /// §5), which `form.submit` then runs with the form's values.
    Run(CommandId),
    /// Edit the text of the field `usize` of the open form (ADR 0027 §7): a choice field picks
    /// the option whose letter the text is, any other field takes the text; the field's error
    /// is cleared. A no-op without an open form.
    FormEdit(usize, String),
    /// An engine job finished (ADR 0026 §3).
    EngineDone(JobId, EngineResponse),
    /// An engine job could not run because there is no engine (the worker could not start);
    /// the text says why.
    EngineUnavailable(JobId, String),
}
