//! AkinoCAS's MCP server: `akinocas --mcp` speaks the Model Context Protocol over stdio, with one
//! stateful session per server process.

mod server;
pub(crate) mod tools;

use std::path::PathBuf;

use acas_engine::WorkerCommand;

/// Where a server process runs its engine jobs.
#[derive(Clone, Debug)]
pub enum EngineSource {
    /// A worker child process of the app binary (`--engine-worker`).
    Worker(WorkerCommand),
    /// A scripted in-process engine: responses are read from `script` (a JSON array of
    /// `EngineResponse`s, answered in order), and every request is written to `record` (a JSON
    /// array of `EngineRequest`s) when the server quits. For tests.
    Fake {
        /// The scripted responses, as a JSON file.
        script: PathBuf,
        /// Where the recorded requests are written on exit.
        record: Option<PathBuf>,
    },
}

/// Serves MCP over stdin/stdout until the client disconnects, running engine jobs on `source`.
/// `file`, when given, is the session file the server validates and loads before serving.
/// Returns the process exit code.
pub fn serve_stdio_with(file: Option<PathBuf>, source: EngineSource) -> i32 {
    // stdout carries the JSON-RPC protocol, so logs go to stderr only; try_init leaves an
    // already installed subscriber in charge instead of failing.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
    // rmcp drives stdin/stdout through tokio, so the service runs on a dedicated thread with its
    // own current-thread runtime; this call stays a plain blocking function for any caller.
    match std::thread::spawn(move || server::run(file, source)).join() {
        Ok(exit_code) => exit_code,
        Err(_) => {
            eprintln!("acas-mcp: the server thread panicked");
            1
        }
    }
}

/// Serves MCP over stdin/stdout with the app's own `--engine-worker` as the engine. `file`, when
/// given, is the session file the server validates and loads before serving. Returns the process
/// exit code.
pub fn serve_stdio(file: Option<PathBuf>) -> i32 {
    let worker = match std::env::current_exe() {
        Ok(program) => WorkerCommand {
            program,
            args: vec!["--engine-worker".to_owned()],
        },
        Err(err) => {
            eprintln!("acas-mcp: cannot locate this executable: {err}");
            return 1;
        }
    };
    serve_stdio_with(file, EngineSource::Worker(worker))
}
