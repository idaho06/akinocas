//! Running the engine jobs that update() asks for against the real engine.

use std::collections::VecDeque;

use acas_commands::{Action, AppState, Effect, Registry, update};
use acas_engine::{CancelToken, Engine};
use acas_symplex::SymplexEngine;

/// Runs the effects' engine jobs, feeding each answer back through update() — an answer can
/// start the next job, so this loops until no job is left.
pub fn drain(
    state: &mut AppState,
    registry: &Registry,
    engine: &mut SymplexEngine,
    effects: Vec<Effect>,
) {
    let mut queue: VecDeque<Effect> = effects.into();
    while let Some(effect) = queue.pop_front() {
        if let Effect::RunEngine(job, request) = effect {
            let response = engine.run(&request, &CancelToken::new());
            queue.extend(update(state, registry, Action::EngineDone(job, response)));
        }
    }
}
