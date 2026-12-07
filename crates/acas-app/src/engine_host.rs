//! The engine host (implementation-plan P6.7b; ADR 0026 §3, ADR 0027 §2, §3): the engine runs on
//! one background thread, so a long computation never freezes the window. The thread owns the
//! engine — made by a factory on the FIRST job, so a worker process starts with the first
//! engine command, not when the window opens (Phase 4 follow-up 3) — receives jobs over a
//! channel and sends the replies back over another. Dropping the host closes the job channel
//! and the thread ends, dropping the engine (a worker process is killed then). When the app
//! has set its egui context as the waker ([`EngineHost::set_waker`]), the thread also wakes the
//! UI right after each reply, so the answer shows without any input.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use acas_commands::JobId;
use acas_engine::{CancelToken, Engine, EngineError, EngineRequest, EngineResponse};
use eframe::egui;

use crate::status::JobClock;

/// The name of the engine thread.
const THREAD_NAME: &str = "acas-engine";

/// Makes the engine on the engine thread, which owns it: called on the first job — and again
/// after a failed attempt — so a worker process starts with the first engine command, not when
/// the window opens.
pub(crate) type EngineFactory<E> = Box<dyn FnMut() -> Result<E, String> + Send>;

/// One job for the engine thread.
struct Job {
    /// The app-side job id, echoed in the reply.
    job: JobId,
    /// What to compute.
    request: EngineRequest,
    /// The token the app sets to cancel this job.
    cancel: CancelToken,
}

/// The engine thread's answer to one job.
pub(crate) struct Reply {
    /// The job this answers.
    pub(crate) job: JobId,
    /// The engine's response, or why there was no engine to run it (the factory failed; it is
    /// tried again on the next request).
    pub(crate) result: Result<EngineResponse, String>,
}

/// The app's side of the engine thread: jobs go out through [`EngineHost::submit`], replies
/// come back through [`EngineHost::take_replies`], and [`EngineHost::cancel`] sets a pending
/// job's cancel token. The engine itself is made lazily on the thread by the factory
/// [`EngineHost::new`] was given; every request sent is recorded in [`EngineHost::requests`]
/// and timed on the [`JobClock`] the status line shows as [`EngineHost::time_text`]. With the
/// waker set ([`EngineHost::set_waker`]), the thread wakes the UI after each reply.
pub(crate) struct EngineHost {
    /// The job channel's app side.
    jobs: Sender<Job>,
    /// The reply channel's app side.
    replies: Receiver<Reply>,
    /// The cancel tokens of the jobs sent and not answered yet.
    tokens: HashMap<JobId, CancelToken>,
    /// Every request sent so far, in order.
    requests: Vec<EngineRequest>,
    /// The status line's time part: when the pending job was sent, and the last answered job's
    /// compute time.
    clock: JobClock,
    /// The egui context the engine thread wakes after sending a reply, set by
    /// [`Self::set_waker`]; shared with the thread.
    waker: Arc<Mutex<Option<egui::Context>>>,
}

impl EngineHost {
    /// Starts the engine thread with `factory`. The engine is NOT made yet: the thread calls
    /// `factory` on the first job it receives. A thread that cannot even start is not an error
    /// here — the job channel's receiver is dropped with the failed spawn, so every
    /// [`Self::submit`] then answers "engine not available".
    pub(crate) fn new<E: Engine + 'static>(factory: EngineFactory<E>) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<Job>();
        let (reply_tx, reply_rx) = mpsc::channel::<Reply>();
        let waker = Arc::new(Mutex::new(None));
        let _ = thread::Builder::new().name(THREAD_NAME.to_owned()).spawn({
            let waker = waker.clone();
            move || thread_loop(factory, job_rx, reply_tx, waker)
        });
        Self {
            jobs: job_tx,
            replies: reply_rx,
            tokens: HashMap::new(),
            requests: Vec::new(),
            clock: JobClock::new(),
            waker,
        }
    }

    /// Sets the egui context the engine thread wakes right after sending a reply, so the
    /// answer shows without any input (P6.7b): the app calls this from every frame; cloning a
    /// context is cheap.
    pub(crate) fn set_waker(&mut self, ctx: egui::Context) {
        if let Ok(mut waker) = self.waker.lock() {
            *waker = Some(ctx);
        }
    }

    /// Sends a job to the engine thread, remembers its cancel token, records the request and
    /// starts the clock. `Err(reason)` when the thread is gone (its channel closed), which the
    /// runtime answers as an engine that is not available.
    pub(crate) fn submit(&mut self, job: JobId, request: EngineRequest) -> Result<(), String> {
        let cancel = CancelToken::new();
        self.jobs
            .send(Job {
                job,
                request: request.clone(),
                cancel: cancel.clone(),
            })
            .map_err(|_| "the engine thread is gone".to_owned())?;
        self.tokens.insert(job, cancel);
        self.requests.push(request);
        self.clock.job_sent();
        Ok(())
    }

    /// Every request sent so far, in order.
    pub(crate) fn requests(&self) -> &[EngineRequest] {
        &self.requests
    }

    /// The status line's time part's text, if there is one (see [`JobClock::text`]).
    pub(crate) fn time_text(&self) -> Option<String> {
        self.clock.text()
    }

    /// Sets the cancel token of a job sent earlier; a no-op for a job that is not pending.
    pub(crate) fn cancel(&mut self, job: JobId) {
        if let Some(token) = self.tokens.get(&job) {
            token.cancel();
        }
    }

    /// Drains every reply the engine thread has sent so far, forgetting their cancel tokens
    /// and timing each on the clock.
    pub(crate) fn take_replies(&mut self) -> Vec<Reply> {
        let replies: Vec<Reply> = self.replies.try_iter().collect();
        for reply in &replies {
            self.tokens.remove(&reply.job);
            self.clock.job_answered(reply.timed());
        }
        replies
    }
}

impl Reply {
    /// Whether this reply gets a compute time in the status line: a result or an engine error
    /// yes; a cancelled job or an unavailable engine no.
    fn timed(&self) -> bool {
        !matches!(&self.result, Err(_) | Ok(Err(EngineError::Cancelled)))
    }
}

/// The engine thread's loop: runs each job on the engine — made on the first job, and again
/// after a failed attempt — and sends the reply back, waking the UI through `waker` so the
/// answer shows without any input. Ends when the job channel closes — the host was dropped —
/// which drops the engine, killing a worker process.
fn thread_loop<E: Engine + 'static>(
    mut factory: EngineFactory<E>,
    job_queue: Receiver<Job>,
    reply_queue: Sender<Reply>,
    waker: Arc<Mutex<Option<egui::Context>>>,
) {
    let mut slot: Option<E> = None;
    while let Ok(job) = job_queue.recv() {
        // Make the engine on the first job — and again after a failed attempt, which leaves
        // the slot empty — then run the job on it.
        let result = match slot.as_mut() {
            Some(engine) => Ok(engine.run(&job.request, &job.cancel)),
            None => match factory() {
                Ok(made) => Ok(slot.insert(made).run(&job.request, &job.cancel)),
                Err(reason) => Err(reason),
            },
        };
        if reply_queue
            .send(Reply {
                job: job.job,
                result,
            })
            .is_err()
        {
            break;
        }
        // Wake the UI, so the reply is drawn without any input (P6.7b).
        if let Ok(waker) = waker.lock()
            && let Some(ctx) = waker.as_ref()
        {
            ctx.request_repaint();
        }
    }
}
