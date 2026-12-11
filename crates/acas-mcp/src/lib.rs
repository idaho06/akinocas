//! AkinoCAS's MCP server: `akinocas --mcp` speaks the Model Context Protocol over stdio, with one
//! stateful session per server process.

mod content;
mod server;
pub(crate) mod tools;

#[cfg(feature = "test-serve")]
pub use server::AkinoServer;

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use acas_commands::McpRequest;
use acas_engine::WorkerCommand;

/// The per-call time limit of an engine job when the caller does not override it (60 s).
pub const DEFAULT_TIME_LIMIT_MS: u64 = 60_000;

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

/// Installs the stderr-only tracing subscriber: stdout carries the JSON-RPC protocol, so logs
/// go to stderr only; `try_init` leaves an already installed subscriber in charge instead of
/// failing.
fn install_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
}

/// Runs `serve` on a dedicated thread and returns its exit code. rmcp drives stdin/stdout
/// through tokio, so the service runs on its own current-thread runtime inside the thread;
/// this call stays a plain blocking function for any caller. A panicking thread is exit code 1.
fn serve_on_thread(serve: impl FnOnce() -> i32 + Send + 'static) -> i32 {
    match std::thread::spawn(serve).join() {
        Ok(exit_code) => exit_code,
        Err(_) => {
            eprintln!("acas-mcp: the server thread panicked");
            1
        }
    }
}

/// Serves MCP over stdin/stdout until the client disconnects, running engine jobs on `source`.
/// `file`, when given, is the session file the server validates and loads before serving.
/// Returns the process exit code.
pub fn serve_stdio_with(file: Option<PathBuf>, source: EngineSource) -> i32 {
    install_tracing();
    serve_on_thread(move || server::run(file, source))
}

/// Serves MCP over stdin/stdout with the windowed backend: the server owns no session and no
/// engine — every tool call is forwarded as an [`McpRequest`] on `requests`, which the windowed
/// app drains each frame with `acas_commands::update()`. Every ping on `notify` — the app sends
/// one per frame in which the session revision changed — becomes a
/// `notifications/resources/updated` for subscribed clients. Returns the process exit code.
pub fn serve_stdio_windowed(
    requests: Sender<McpRequest>,
    notify: std::sync::mpsc::Receiver<()>,
) -> i32 {
    install_tracing();
    serve_on_thread(move || server::run_windowed(requests, notify))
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

/// The in-process test API: a server with the windowed backend, served over any async
/// read/write pair — the tests use a tokio duplex pipe.
#[cfg(feature = "test-serve")]
pub mod testing {
    use std::sync::mpsc::Sender;

    use acas_commands::McpRequest;
    use rmcp::ServiceExt as _;

    use crate::server::AkinoServer;

    /// Builds the server with the windowed backend: every tool call goes out on `requests` for
    /// the test's app-side loop to drain with `update()`, and `notify` carries the app→server
    /// session-change pings the app's frame loop sends.
    pub fn windowed_server(
        requests: Sender<McpRequest>,
        notify: std::sync::mpsc::Receiver<()>,
    ) -> AkinoServer {
        AkinoServer::windowed_with_notify(requests, Some(notify))
    }

    /// Serves `server` over the `io` pair until the peer closes; Ok means the service quit
    /// cleanly.
    pub async fn serve_over<R, W>(
        server: AkinoServer,
        io: (R, W),
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
    where
        R: tokio::io::AsyncRead + Send + Unpin + 'static,
        W: tokio::io::AsyncWrite + Send + Unpin + 'static,
    {
        let wiring = server.clone();
        let service = server.serve(io).await?;
        crate::server::wire_notifications(&wiring, service.peer().clone());
        service.waiting().await?;
        Ok(())
    }
}
