//! Helpers shared by the command integration tests. Each test file uses only some of them.
#![allow(dead_code)]

use acas_commands::effect::run_engine_job;
use acas_commands::{Action, AppState, DemoPlayback, DemoStatus, Effect, JobId, Registry, update};
use acas_engine::EngineResponse;

pub fn registry() -> Registry {
    Registry::builtin()
}

pub fn status(state: &AppState) -> String {
    state.status_text(&registry())
}

pub fn playing(state: &AppState) -> &DemoPlayback {
    let DemoStatus::Playing(playback) = &state.demo else {
        panic!("no demo is playing");
    };
    playback
}

pub fn done(state: &mut AppState, job: JobId, response: EngineResponse) -> Vec<Effect> {
    update(state, &registry(), Action::EngineDone(job, response))
}

/// The one `RunEngine` job in `effects`.
pub fn job(effects: &[Effect]) -> JobId {
    job_opt(effects).expect("a RunEngine effect")
}

/// The one `RunEngine` job in `effects`, if any.
pub fn job_opt(effects: &[Effect]) -> Option<JobId> {
    run_engine_job(effects)
}
