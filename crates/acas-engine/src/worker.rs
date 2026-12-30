//! The worker's serve loop. `acas-app --engine-worker` runs it over
//! stdin and stdout.

use crate::{
    CancelToken, Engine, EngineError, EngineRequest, EngineResponse, PROTOCOL_VERSION, Ready,
    WorkerReply, WorkerRequest,
};
use acas_expr::{ParseErrorKind, parse_canonical, print_canonical};
use acas_i18n::Text;
use std::any::Any;
use std::io::{self, BufRead, Write};
use std::thread;
use std::time::Instant;
use tracing::{debug, warn};

/// How [`serve_with`] runs jobs and caps results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServeConfig {
    /// The stack of each job's thread, in bytes. symplex recurses deeply.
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

/// The most characters one request line may have: 64 times the default result cap, leaving
/// room for a definition environment and the JSON framing around a result-sized expression.
/// [`crate::ProcessRunner`] refuses a larger request before sending it.
pub const MAX_REQUEST_CHARS: usize = 64 * ServeConfig::DEFAULT_MAX_CHARS;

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
/// - writes [`crate::Ready`] first, with the engine's capabilities, then one
///   [`crate::WorkerReply`] line per request line, and flushes after each line;
/// - runs one job at a time, each on a thread with `config.stack_size`;
/// - a panic in a job becomes `EngineError::Internal("panic: <message>")`, and serving goes on;
/// - a result is capped before it is replied (see `check_caps`): nesting deeper than
///   [`MAX_RESULT_DEPTH`] levels, a canonical text over `config.max_chars` characters, or a
///   text `parse_canonical` refuses as too deep give `EngineError::TooLarge`, and any other
///   parse failure `EngineError::Internal` "result does not parse back: …";
/// - a line that does not parse gives a reply with `EngineError::Internal`, with the job id
///   read from the line if it can be, and 0 otherwise;
/// - EOF on `input` returns `Ok(())`. An I/O error is returned.
pub fn serve_with<E: Engine>(
    mut engine: E,
    input: impl BufRead,
    mut output: impl Write,
    config: ServeConfig,
) -> io::Result<()> {
    let ready = serde_json::to_string(&Ready {
        protocol: PROTOCOL_VERSION,
        capabilities: engine.capabilities(),
    })
    .map_err(io::Error::other)?;
    write_line(&mut output, &ready)?;
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let (job, response) = match serde_json::from_str::<WorkerRequest>(&line) {
            Ok(req) => {
                let start = Instant::now();
                let response = run_job(&mut engine, &req.request, config)?;
                debug!(
                    job = req.job,
                    elapsed_ms = start.elapsed().as_millis() as u64,
                    "job done"
                );
                (req.job, response)
            }
            Err(e) => {
                let job = job_id_of(&line);
                warn!(job, error = %e, "cannot read request line");
                (
                    job,
                    Err(EngineError::Internal(format!("cannot read request: {e}"))),
                )
            }
        };
        let reply = WorkerReply { job, response };
        let text = serde_json::to_string(&reply).map_err(io::Error::other)?;
        write_line(&mut output, &text)?;
    }
    Ok(())
}

/// Writes one protocol line (the text plus a newline) and flushes.
fn write_line(output: &mut impl Write, text: &str) -> io::Result<()> {
    writeln!(output, "{text}")?;
    output.flush()
}

/// The `job` field of a line that is not a request, or 0 when it has none.
fn job_id_of(line: &str) -> u64 {
    serde_json::from_str::<serde_json::Value>(line)
        .ok()
        .and_then(|value| value.get("job")?.as_u64())
        .unwrap_or(0)
}

/// Runs one job on a thread with `config.stack_size` (printing and parsing a deep result needs
/// the stack too), caps its result, and turns a panic into an internal error. A thread that
/// cannot be spawned is an I/O error.
fn run_job<E: Engine>(
    engine: &mut E,
    req: &EngineRequest,
    config: ServeConfig,
) -> io::Result<EngineResponse> {
    thread::scope(|scope| {
        let job = thread::Builder::new()
            .name("engine-job".into())
            .stack_size(config.stack_size)
            .spawn_scoped(scope, || {
                check_caps(engine.run(req, &CancelToken::new()), config.max_chars)
            })?;
        Ok(job.join().unwrap_or_else(|payload| {
            let message = panic_message(&*payload);
            warn!(error = %message, "job panicked");
            Err(EngineError::Internal(format!("panic: {message}")))
        }))
    })
}

/// The deepest result tree the worker prints. A deeper one is refused as too
/// large before it is printed, because printing recurses once per level and could overflow the
/// job thread's stack.
pub const MAX_RESULT_DEPTH: usize = 1_000;

/// The `TooLarge` message of a result that nests too deeply: deeper than [`MAX_RESULT_DEPTH`],
/// or with a canonical text `parse_canonical` refuses as too deep.
const NESTS_TOO_DEEPLY: &str = "result nests too deeply";

/// [`NESTS_TOO_DEEPLY`] as the error's text.
fn nests_too_deeply() -> Text {
    Text::new("msg-engine-nests", NESTS_TOO_DEEPLY)
}

/// Caps an `Ok` result: each result may nest at most [`MAX_RESULT_DEPTH`] levels — checked
/// first, before printing, because printing recurses once per level and a deeper tree could
/// overflow the job thread's stack — its canonical text may have at most `max_chars`
/// characters, and it must parse back. Over the depth cap or a parser depth failure gives
/// `TooLarge` [`NESTS_TOO_DEEPLY`], over the character cap `TooLarge` "result has N
/// characters", any other parse failure `Internal` "result does not parse back: …". An
/// `Err` passes through unchanged.
fn check_caps(response: EngineResponse, max_chars: usize) -> EngineResponse {
    let Ok(output) = response else {
        return response;
    };
    for expr in &output.results {
        if expr.depth() > MAX_RESULT_DEPTH {
            return Err(EngineError::TooLarge(nests_too_deeply()));
        }
        let text = print_canonical(expr);
        let chars = text.chars().count();
        if chars > max_chars {
            return Err(EngineError::TooLarge(
                Text::new(
                    "msg-engine-result-chars",
                    format!("result has {chars} characters"),
                )
                .count(chars),
            ));
        }
        if let Err(err) = parse_canonical(&text) {
            return Err(match err.kind {
                ParseErrorKind::TooDeep => EngineError::TooLarge(nests_too_deeply()),
                _ => EngineError::Internal(format!("result does not parse back: {err}")),
            });
        }
    }
    Ok(output)
}

/// The message of a panic payload, or "unknown panic".
fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".into()
    }
}
