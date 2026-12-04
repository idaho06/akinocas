//! The process runner: the engine in a worker process, with a time limit and cancellation
//! (implementation-plan P4.3; ADR 0011, ADR 0024 §5).

use crate::{CancelToken, Capabilities, Engine, EngineError, EngineRequest, EngineResponse};
use std::path::PathBuf;
use std::time::Duration;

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
    _todo: (),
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
        let _ = cmd;
        todo!("P4.3")
    }

    /// The current worker's process id, if a worker is running.
    pub fn worker_id(&self) -> Option<u32> {
        todo!("P4.3")
    }
}

impl Engine for ProcessRunner {
    fn capabilities(&self) -> Capabilities {
        todo!("P4.3")
    }

    fn run(&mut self, req: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        let _ = (req, cancel);
        todo!("P4.3")
    }
}

impl Drop for ProcessRunner {
    /// Closes the worker's stdin, kills it and waits for it (P4.3).
    fn drop(&mut self) {}
}
