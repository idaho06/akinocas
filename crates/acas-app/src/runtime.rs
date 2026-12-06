//! The effect runtime (ADR 0026 §3, as amended by ADR 0027 §2; implementation-plan P6.7b):
//! applies an [`Action`] with `update()` and runs the effects it returns, in order, until none
//! are left. Engine jobs do NOT run here — [`Effect::RunEngine`] sends the job to the engine
//! thread (the engine answers on a later frame with [`Action::EngineDone`] or
//! [`Action::EngineUnavailable`], fed back through this same dispatch), and
//! [`Effect::CancelEngine`] sets the job's cancel token.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use acas_commands::{Action, AppState, Effect, Registry, update};

use crate::engine_host::EngineHost;

/// The status line's time part (derive-reference §1 and check 22), measured here in the app
/// with [`Instant`], not in acas-commands: [`Self::job_sent`] is called when a job is submitted
/// to the host — the moment [`AppState::busy`] becomes true — and [`Self::job_answered`] when
/// its reply is collected.
pub(crate) struct JobClock {
    /// When the pending job was sent, if one is pending — exactly while [`AppState::busy`].
    started: Option<Instant>,
    /// How long the last answered job took, when it was answered with a result or an engine
    /// error; kept until the next job starts. `None` after a cancelled job or an unavailable
    /// engine, and before any job.
    last: Option<Duration>,
}

impl JobClock {
    /// A clock with no job sent yet.
    pub(crate) fn new() -> Self {
        Self {
            started: None,
            last: None,
        }
    }

    /// Records that a job was submitted now: the time part counts up from here while the job
    /// runs, and any earlier compute time is forgotten (it is kept only until the next job
    /// starts).
    pub(crate) fn job_sent(&mut self) {
        self.started = Some(Instant::now());
        self.last = None;
    }

    /// Records the pending job's answer: `timed` when it was answered with a result or an
    /// engine error — its elapsed time becomes the compute time, kept until the next job
    /// starts — and `!timed` when it was cancelled or the engine was unavailable — no time
    /// part.
    pub(crate) fn job_answered(&mut self, timed: bool) {
        self.last = match (self.started.take(), timed) {
            (Some(start), true) => Some(start.elapsed()),
            _ => None,
        };
    }

    /// The time part's text, if there is one: `computing… {t:.1} seconds` while the job runs
    /// (`t` counting up from [`Self::job_sent`]), else `Compute time: {t:.1} seconds` with the
    /// last answered job's elapsed time.
    pub(crate) fn text(&self) -> Option<String> {
        if let Some(start) = self.started {
            Some(format!(
                "computing… {:.1} seconds",
                start.elapsed().as_secs_f64()
            ))
        } else {
            self.last
                .map(|d| format!("Compute time: {:.1} seconds", d.as_secs_f64()))
        }
    }
}

/// Applies `action` to `state` and runs the effects it returns, in order, until none are
/// left. Each [`Effect::RunEngine`] is submitted to `host` — which records the request, and
/// starts `clock` — and answered later, as another action through this dispatch; when the
/// host is gone, the job is answered [`Action::EngineUnavailable`] at once. Each
/// [`Effect::CancelEngine`] sets that job's cancel token on the host.
pub(crate) fn dispatch(
    state: &mut AppState,
    registry: &Registry,
    host: &mut EngineHost,
    clock: &mut JobClock,
    action: Action,
) {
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
                } else {
                    clock.job_sent();
                }
            }
            Effect::CancelEngine(job) => host.cancel(job),
        }
    }
}
