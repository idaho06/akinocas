//! The effect runtime (ADR 0026 §3, as amended by ADR 0027 §2; implementation-plan P6.7b):
//! applies an [`Action`] with `update()` and runs the effects it returns, in order, until none
//! are left. Engine jobs do NOT run here — [`Effect::RunEngine`] sends the job to the engine
//! thread (the engine answers on a later frame with [`Action::EngineDone`] or
//! [`Action::EngineUnavailable`], fed back through this same dispatch), and
//! [`Effect::CancelEngine`] sets the job's cancel token. Each [`Effect::InsertText`] is
//! returned to the caller — the app's text widgets own the caret, so inserting there is the
//! app's, not this loop's (P6.2c; interaction.md §5).

use std::collections::VecDeque;

use acas_commands::{Action, AppState, Effect, Registry, update};

use crate::engine_host::EngineHost;

/// Applies `action` to `state` and runs the effects it returns, in order, until none are
/// left. Each [`Effect::RunEngine`] is submitted to `host` — which records the request and
/// times it on its clock — and answered later, as another action through this dispatch; when
/// the host is gone, the job is answered [`Action::EngineUnavailable`] at once. Each
/// [`Effect::CancelEngine`] sets that job's cancel token on the host. Returns every
/// [`Effect::InsertText`]'s text: the form panel (P6.2c) and the author line's text widget
/// own the caret, so inserting at it is the app's, not this loop's (interaction.md §5).
pub(crate) fn dispatch(
    state: &mut AppState,
    registry: &Registry,
    host: &mut EngineHost,
    action: Action,
) -> Vec<String> {
    let mut inserts = Vec::new();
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
            Effect::InsertText(text) => inserts.push(text),
        }
    }
    inserts
}
