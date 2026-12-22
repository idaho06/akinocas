//! Helpers shared by the command integration tests. Each test file uses only some of them.
#![allow(dead_code)]

use acas_commands::effect::run_engine_job;
use acas_commands::{
    Action, AppState, CommandId, DemoPlayback, DemoStatus, Effect, JobId, Registry, update,
};
use acas_engine::{EngineOp, EngineOutput, EngineResponse};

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

/// `P` on what cannot be plotted as written, the engine answering with the expression
/// unchanged.
#[track_caller]
pub fn plot_unsimplified(state: &mut AppState) {
    let effects = update(state, &registry(), Action::Run(CommandId::new("plot.add")));
    let [Effect::RunEngine(job, request)] = effects.as_slice() else {
        panic!("expected one engine job: {effects:?}");
    };
    let EngineOp::Simplify { expr, .. } = &request.op else {
        panic!("{:?}", request.op);
    };
    let reply = Ok(EngineOutput {
        results: vec![expr.clone()],
        note: None,
        warning: None,
    });
    done(state, *job, reply);
}
