//! The process runner: the engine in a worker process, with a time limit and cancellation.

use crate::{
    CancelToken, Capabilities, Engine, EngineError, EngineRequest, EngineResponse,
    MAX_REQUEST_CHARS, PROTOCOL_VERSION, Ready, WorkerReply,
};
use acas_i18n::Text;
use serde::Serialize;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

/// How to start a worker: `program args…`. The worker speaks the line protocol of
/// [`crate::serve`] on stdin and stdout; its stderr is inherited.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerCommand {
    /// The executable.
    pub program: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
}

/// Runs requests in one warm worker process.
///
/// - `run` sends the request and waits for the reply with the same job id. Replies with other
///   job ids are dropped.
/// - When `time_limit_ms` passes, the worker is killed and a new one started, and the answer is
///   `EngineError::Timeout`.
/// - When the cancel token is set (checked every [`ProcessRunner::POLL`]), likewise, and the
///   answer is `EngineError::Cancelled`.
/// - When the worker exits or closes stdout, the answer is
///   `EngineError::Internal("engine worker stopped")`, and a new worker is started.
/// - `capabilities()` are the ones the worker announced in its `Ready` line.
/// - Dropping the runner closes the worker's stdin, kills it and waits for it.
#[derive(Debug)]
pub struct ProcessRunner {
    /// How to start a worker again after a kill.
    cmd: WorkerCommand,
    /// The current worker, if one is running.
    worker: Option<Worker>,
    /// The capabilities the current worker announced in its `Ready` line.
    capabilities: Capabilities,
    /// The job id of the next request.
    next_job: u64,
}

impl ProcessRunner {
    /// How often a waiting `run` checks the cancel token.
    pub const POLL: Duration = Duration::from_millis(10);
    /// How long a new worker may take to send its `Ready` line.
    pub const START_TIMEOUT: Duration = Duration::from_secs(10);

    /// Starts one worker and waits for its `Ready` line. A worker that cannot be started, whose
    /// first line is not `Ready`, that sends nothing within [`Self::START_TIMEOUT`], or that
    /// speaks another protocol version is `EngineError::Internal`.
    pub fn new(cmd: WorkerCommand) -> Result<Self, EngineError> {
        let (worker, capabilities) = spawn_worker(&cmd)?;
        Ok(Self {
            cmd,
            worker: Some(worker),
            capabilities,
            next_job: 1,
        })
    }

    /// The current worker's process id, if a worker is running.
    pub fn worker_id(&self) -> Option<u32> {
        self.worker.as_ref().map(|worker| worker.child.id())
    }

    /// Starts a worker and stores it with the capabilities it announced; a failure is logged
    /// and goes back to the caller.
    fn respawn(&mut self) -> Result<(), EngineError> {
        match spawn_worker(&self.cmd) {
            Ok((worker, capabilities)) => {
                self.capabilities = capabilities;
                self.worker = Some(worker);
                Ok(())
            }
            Err(err) => {
                warn!(error = %err, "worker respawn failed");
                Err(err)
            }
        }
    }

    /// Kills the current worker, if any, and starts a new one right away. When the new one cannot
    /// start, the runner is left without a worker and the next `run` tries again.
    fn replace_worker(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.kill();
        }
        let _ = self.respawn();
    }

    /// Logs `reason` for job `job`, kills the current worker and starts a new one, and answers
    /// with `error`.
    fn kill_worker(
        &mut self,
        job: u64,
        reason: &'static str,
        error: EngineError,
    ) -> EngineResponse {
        warn!(job, reason, "worker killed");
        self.replace_worker();
        Err(error)
    }

    /// Waits for the reply with job id `job` until `time_limit_ms` passes or `cancel` is set;
    /// `start` is when the job was sent, for the reply's elapsed time.
    fn wait_reply(
        &mut self,
        job: u64,
        time_limit_ms: u64,
        cancel: &CancelToken,
        start: Instant,
    ) -> EngineResponse {
        let deadline = Instant::now().checked_add(Duration::from_millis(time_limit_ms));
        loop {
            if cancel.is_cancelled() {
                return self.kill_worker(job, "cancelled", EngineError::Cancelled);
            }
            let now = Instant::now();
            let wait = match deadline {
                Some(deadline) if now >= deadline => {
                    return self.kill_worker(job, "timeout", EngineError::Timeout);
                }
                Some(deadline) => Self::POLL.min(deadline - now),
                None => Self::POLL,
            };
            let received = match self.worker.as_mut() {
                Some(worker) => worker.lines.recv_timeout(wait),
                None => Err(RecvTimeoutError::Disconnected),
            };
            match received {
                Ok(line) => {
                    if let Some(response) = reply_for(&line, job) {
                        debug!(
                            job,
                            elapsed_ms = start.elapsed().as_millis() as u64,
                            "reply received"
                        );
                        return response;
                    }
                    // A stale reply or a junk line: drop it and keep waiting.
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return self.kill_worker(
                        job,
                        "worker stopped",
                        EngineError::Internal("engine worker stopped".into()),
                    );
                }
            }
        }
    }
}

impl Engine for ProcessRunner {
    fn capabilities(&self) -> Capabilities {
        self.capabilities.clone()
    }

    /// Sends `req` as one line and waits for the reply. A line over [`MAX_REQUEST_CHARS`]
    /// is refused with [`EngineError::TooLarge`] before anything is sent: the worker reads
    /// a whole line before looking at it, so the sender enforces the cap.
    fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        if self.worker.is_none() {
            self.respawn()?;
        }
        let job = self.next_job;
        self.next_job += 1;
        let line = serde_json::to_string(&WorkerRequestRef { job, request: req })
            .map_err(|e| EngineError::Internal(format!("cannot serialize request: {e}")))?;
        if line.len() > MAX_REQUEST_CHARS {
            let chars = line.chars().count();
            return Err(EngineError::TooLarge(
                Text::new(
                    "msg-engine-request-chars",
                    format!("request has {chars} characters"),
                )
                .count(chars),
            ));
        }
        let start = Instant::now();
        let sent = self
            .worker
            .as_mut()
            .is_some_and(|worker| send(worker, &line).is_ok());
        if !sent {
            return self.kill_worker(
                job,
                "worker stopped",
                EngineError::Internal("engine worker stopped".into()),
            );
        }
        debug!(job, "job sent");
        self.wait_reply(job, req.time_limit_ms, cancel, start)
    }
}

impl Drop for ProcessRunner {
    /// Closes the worker's stdin, kills it and waits for it.
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.kill();
        }
    }
}

/// A running worker process: its child, its stdin (closed early by `kill`) and the channel of
/// its stdout lines.
#[derive(Debug)]
struct Worker {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Worker {
    /// Waits for the worker's first stdout line and checks that it is a [`Ready`] for
    /// [`PROTOCOL_VERSION`]; returns the capabilities it announces.
    fn await_ready(&self) -> Result<Capabilities, EngineError> {
        let ready = self
            .lines
            .recv_timeout(ProcessRunner::START_TIMEOUT)
            .ok()
            .and_then(|line| serde_json::from_str::<Ready>(&line).ok())
            .ok_or_else(|| EngineError::Internal("engine worker did not say Ready".into()))?;
        if ready.protocol != PROTOCOL_VERSION {
            return Err(EngineError::Internal(format!(
                "engine worker speaks protocol {}",
                ready.protocol
            )));
        }
        Ok(ready.capabilities)
    }

    /// Closes the worker's stdin, kills it and waits for it, so no zombie remains. Errors are
    /// ignored: the worker is dead either way.
    fn kill(mut self) {
        drop(self.stdin);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A borrowed form of a [`WorkerRequest`](crate::WorkerRequest) for serializing a request
/// without cloning it. The field names are the same, so the JSON line is byte-identical.
#[derive(Serialize)]
struct WorkerRequestRef<'a> {
    job: u64,
    request: &'a EngineRequest,
}

/// Spawns `cmd`'s worker with a reader thread on its stdout and waits for its `Ready` line,
/// returning the worker and the capabilities it announced. Any failure kills the child and is
/// an `EngineError::Internal` naming the cause.
fn spawn_worker(cmd: &WorkerCommand) -> Result<(Worker, Capabilities), EngineError> {
    let mut child = Command::new(&cmd.program)
        .args(&cmd.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| EngineError::Internal(format!("cannot start engine worker: {e}")))?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| EngineError::Internal("cannot start engine worker: no stdin pipe".into()))?;
    let worker = Worker {
        stdin,
        lines: stdout_lines(child.stdout.take()),
        child,
    };
    match worker.await_ready() {
        Ok(capabilities) => {
            info!(pid = worker.child.id(), "worker spawned");
            Ok((worker, capabilities))
        }
        Err(e) => {
            worker.kill();
            Err(e)
        }
    }
}

/// Starts the detached `engine-reader` thread that sends each of the worker's stdout lines on
/// the returned channel, stopping at EOF or a read error (then the sender is dropped, so the
/// receiver sees `Disconnected`). Without a stdout pipe, or when the thread cannot start, the
/// receiver sees `Disconnected` right away.
fn stdout_lines(stdout: Option<ChildStdout>) -> Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    if let Some(stdout) = stdout {
        let _ = thread::Builder::new()
            .name("engine-reader".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if sender.send(line).is_err() {
                        break;
                    }
                }
            });
    }
    receiver
}

/// Writes one protocol line (the text plus a newline) to the worker's stdin and flushes.
fn send(worker: &mut Worker, line: &str) -> io::Result<()> {
    writeln!(worker.stdin, "{line}")?;
    worker.stdin.flush()
}

/// The response of the reply for job `job` in `line`, if `line` is one.
fn reply_for(line: &str, job: u64) -> Option<EngineResponse> {
    let reply: WorkerReply = serde_json::from_str(line).ok()?;
    (reply.job == job).then_some(reply.response)
}
