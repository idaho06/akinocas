//! The worker's serve loop (implementation-plan P4.2). `acas-app --engine-worker` runs it over
//! stdin and stdout (P4.4).

use crate::Engine;
use std::io::{self, BufRead, Write};

/// How [`serve_with`] runs jobs and caps results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServeConfig {
    /// The stack of each job's thread, in bytes. symplex recurses deeply (S2 §6).
    pub stack_size: usize,
    /// The most characters a result's canonical text may have.
    pub max_chars: usize,
}

impl ServeConfig {
    /// The default job stack: 64 MiB.
    pub const DEFAULT_STACK_SIZE: usize = 64 * 1024 * 1024;
    /// The default result cap: 1,000,000 characters.
    pub const DEFAULT_MAX_CHARS: usize = 1_000_000;
}

impl Default for ServeConfig {
    fn default() -> Self {
        Self {
            stack_size: Self::DEFAULT_STACK_SIZE,
            max_chars: Self::DEFAULT_MAX_CHARS,
        }
    }
}

/// Serves `engine` with the default [`ServeConfig`]. See [`serve_with`].
pub fn serve<E: Engine>(engine: E, input: impl BufRead, output: impl Write) -> io::Result<()> {
    serve_with(engine, input, output, ServeConfig::default())
}

/// Serves `engine` over a line protocol until `input` ends:
///
/// - writes [`crate::Ready`] first, then one [`crate::WorkerReply`] line per request line, and
///   flushes after each line;
/// - runs one job at a time, each on a thread with `config.stack_size`;
/// - a panic in a job becomes `EngineError::Internal("panic: <message>")`, and serving goes on;
/// - a result whose canonical text has more than `config.max_chars` characters gives
///   `EngineError::TooLarge("result has N characters")`; one that `parse_canonical` does not
///   accept gives `EngineError::TooLarge("result nests too deeply")`;
/// - a line that does not parse gives a reply with `EngineError::Internal`, with the job id
///   read from the line if it can be, and 0 otherwise;
/// - EOF on `input` returns `Ok(())`. An I/O error is returned.
pub fn serve_with<E: Engine>(
    engine: E,
    input: impl BufRead,
    output: impl Write,
    config: ServeConfig,
) -> io::Result<()> {
    let _ = (engine, input, output, config);
    todo!("P4.2")
}
