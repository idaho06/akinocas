//! The effect runtime (ADR 0026 §3): applies an [`Action`] with `update()` and runs the
//! effects it returns. Synchronous for now — an engine job blocks the UI thread until the
//! engine answers (the background thread is P6.7).

use std::collections::VecDeque;

use acas_commands::{Action, AppState, Effect, Registry, update};
use acas_engine::{CancelToken, Engine, SyncRunner};

/// Applies `action` to `state` and runs the effects it produces, in order, until none are
/// left. Each [`Effect::RunEngine`] runs its request through `runner` and answers with
/// [`Action::EngineDone`], or with [`Action::EngineUnavailable`] when there is no engine
/// (`Err(reason)`); the answer's own effects join the queue.
pub(crate) fn dispatch<E: Engine>(
    state: &mut AppState,
    registry: &Registry,
    runner: &mut Result<SyncRunner<E>, String>,
    action: Action,
) {
    let mut queue = VecDeque::from(update(state, registry, action));
    while let Some(effect) = queue.pop_front() {
        let answer = match effect {
            // The synchronous runner cannot be interrupted; the background runtime (P6.7b)
            // sets the job's cancel token.
            Effect::CancelEngine(_) => continue,
            Effect::RunEngine(job, request) => match runner.as_mut() {
                Ok(runner) => Action::EngineDone(job, runner.run(&request, &CancelToken::new())),
                Err(reason) => Action::EngineUnavailable(job, reason.clone()),
            },
        };
        queue.extend(update(state, registry, answer));
    }
}
