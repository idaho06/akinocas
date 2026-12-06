//! The engine host (implementation-plan P6.7b; ADR 0026 §3, ADR 0027 §2, §3): the engine runs on
//! one background thread, so a long computation never freezes the window. The thread owns the
//! engine — made by a factory on the FIRST job, so a worker process starts with the first
//! engine command, not when the window opens (Phase 4 follow-up 3) — receives jobs over a
//! channel and sends the replies back over another. Dropping the host closes the job channel
//! and the thread ends, dropping the engine (a worker process is killed then).

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use acas_commands::JobId;
use acas_engine::{CancelToken, Engine, EngineRequest, EngineResponse};

/// The name of the engine thread.
const THREAD_NAME: &str = "acas-engine";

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

/// The engine on its own thread: jobs go out through [`EngineHost::submit`], replies come back
/// through [`EngineHost::take_replies`], and [`EngineHost::cancel`] sets a pending job's cancel
/// token. The engine itself is made lazily by the factory `new` was given.
pub(crate) struct EngineHost<E: Engine + 'static> {
    /// Sends jobs to the engine thread.
    jobs: Sender<Job>,
    /// Receives the engine thread's replies.
    replies: Receiver<Reply>,
    /// The cancel tokens of the jobs sent and not answered yet.
    tokens: HashMap<JobId, CancelToken>,
    /// Keeps the host tied to its engine type.
    engine: PhantomData<E>,
}

impl<E: Engine + 'static> EngineHost<E> {
    /// Starts the engine thread with `factory`. The engine is NOT made yet: the thread calls
    /// `factory` on the first job it receives. A thread that cannot even start is not an error
    /// here — the job channel's receiver is dropped with the failed spawn, so every
    /// [`Self::submit`] then answers "engine not available".
    pub(crate) fn new(factory: Box<dyn FnMut() -> Result<E, String> + Send>) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<Job>();
        let (reply_tx, reply_rx) = mpsc::channel::<Reply>();
        let _ = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || thread_loop(factory, job_rx, reply_tx));
        Self {
            jobs: job_tx,
            replies: reply_rx,
            tokens: HashMap::new(),
            engine: PhantomData,
        }
    }

    /// Sends a job to the engine thread and remembers its cancel token. `Err(reason)` when the
    /// thread is gone (its channel closed), which the runtime answers as an engine that is not
    /// available.
    pub(crate) fn submit(&mut self, job: JobId, request: EngineRequest) -> Result<(), String> {
        let cancel = CancelToken::new();
        self.jobs
            .send(Job {
                job,
                request,
                cancel: cancel.clone(),
            })
            .map_err(|_| "the engine thread is gone".to_owned())?;
        self.tokens.insert(job, cancel);
        Ok(())
    }

    /// Sets the cancel token of a job sent earlier; a no-op for a job that is not pending.
    pub(crate) fn cancel(&mut self, job: JobId) {
        if let Some(token) = self.tokens.get(&job) {
            token.cancel();
        }
    }

    /// Drains every reply the engine thread has sent so far, forgetting their cancel tokens.
    pub(crate) fn take_replies(&mut self) -> Vec<Reply> {
        let replies: Vec<Reply> = self.replies.try_iter().collect();
        for reply in &replies {
            self.tokens.remove(&reply.job);
        }
        replies
    }
}

/// The engine thread's loop: makes the engine with `factory` when the first job arrives (and
/// again after a failed attempt), runs each job on it and sends the reply back. Ends when the
/// job channel closes — the host was dropped — which drops the engine, killing a worker process.
fn thread_loop<E: Engine + 'static>(
    mut factory: Box<dyn FnMut() -> Result<E, String> + Send>,
    job_queue: Receiver<Job>,
    reply_queue: Sender<Reply>,
) {
    let mut engine: Option<E> = None;
    while let Ok(job) = job_queue.recv() {
        let result = match engine.as_mut() {
            Some(engine) => Ok(engine.run(&job.request, &job.cancel)),
            None => match factory() {
                Ok(mut made) => {
                    let result = made.run(&job.request, &job.cancel);
                    engine = Some(made);
                    Ok(result)
                }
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
    }
}
