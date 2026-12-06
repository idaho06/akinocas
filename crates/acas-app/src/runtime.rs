//! The effect runtime (ADR 0026 §3, as amended by ADR 0027 §2; implementation-plan P6.7b):
//! applies an [`Action`] with `update()` and runs the effects it returns, in order, until none
//! are left. Engine jobs do NOT run here — [`Effect::RunEngine`] sends the job to the engine
//! thread (the engine answers on a later frame with [`Action::EngineDone`] or
//! [`Action::EngineUnavailable`], fed back through this same dispatch), and
//! [`Effect::CancelEngine`] sets the job's cancel token.

use std::collections::VecDeque;

use acas_commands::{Action, AppState, Effect, Registry, update};
use acas_engine::{Engine, EngineRequest};

use crate::engine_host::EngineHost;

/// Applies `action` to `state` and runs the effects it produces, in order, until none are left.
/// Each [`Effect::RunEngine`] records the request in `requests` (every request sent, in order)
/// and submits the job to `host` — an answer comes later, as another action through this
/// dispatch; when the host is gone, the job is answered [`Action::EngineUnavailable`] at once.
/// Each [`Effect::CancelEngine`] sets that job's cancel token on the host.
pub(crate) fn dispatch<E: Engine + 'static>(
    state: &mut AppState,
    registry: &Registry,
    host: &mut EngineHost<E>,
    requests: &mut Vec<EngineRequest>,
    action: Action,
) {
    let mut queue = VecDeque::from(update(state, registry, action));
    while let Some(effect) = queue.pop_front() {
        match effect {
            Effect::RunEngine(job, request) => match host.submit(job, request.clone()) {
                Ok(()) => requests.push(request),
                Err(reason) => {
                    queue.extend(update(
                        state,
                        registry,
                        Action::EngineUnavailable(job, reason),
                    ));
                }
            },
            Effect::CancelEngine(job) => host.cancel(job),
        }
    }
}
