//! The MCP server: the rmcp handler for one server process and the stdio loop that runs it.
//!
//! Invariant: stdout is the protocol channel, so only rmcp writes to it; diagnostics go to
//! stderr through the subscriber [`crate::serve_stdio`] installs.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use acas_commands::AppState;
use acas_engine::{
    CancelToken, Engine, EngineError, EngineRequest, EngineResponse, FakeEngine, ProcessRunner,
    SyncRunner, WorkerCommand,
};
use acas_session::Session;
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::router::tool::ToolRouter,
    model::{Implementation, ServerCapabilities, ServerConfig},
    tool_handler,
};

use crate::EngineSource;

/// The engine backend of one server process. Tool calls lock it for the whole job, so engine
/// jobs run one at a time.
pub(crate) enum EngineSlot {
    /// A real engine in a worker process. The runner starts on the first engine job, not at
    /// boot: the `acas-mcp-serve` binary does not implement `--engine-worker`, so a worker
    /// started eagerly there would spawn another server instead of a worker. A startup
    /// failure is remembered, so every tool call reports it instead of retrying.
    Worker {
        /// How to start a worker.
        cmd: WorkerCommand,
        /// The warm worker, once started.
        runner: Option<ProcessRunner>,
        /// Why no worker could be started, when starting failed.
        error: Option<String>,
    },
    /// The scripted engine of the tests, plus where its received requests are written when
    /// the server quits.
    Fake(SyncRunner<FakeEngine>, Option<PathBuf>),
}

impl EngineSlot {
    /// Runs one request on the slot's engine, starting the worker first when the slot is a
    /// worker that has none yet.
    pub(crate) fn run(&mut self, request: &EngineRequest, cancel: &CancelToken) -> EngineResponse {
        match self {
            EngineSlot::Worker { cmd, runner, error } => {
                if runner.is_none() && error.is_none() {
                    match ProcessRunner::new(cmd.clone()) {
                        Ok(created) => *runner = Some(created),
                        Err(err) => *error = Some(err.to_string()),
                    }
                }
                match runner.as_mut() {
                    Some(runner) => runner.run(request, cancel),
                    None => Err(EngineError::Internal(format!(
                        "engine worker unavailable: {}",
                        error.as_deref().unwrap_or("not started")
                    ))),
                }
            }
            EngineSlot::Fake(runner, _) => runner.run(request, cancel),
        }
    }
}

/// The handler served over stdio: the tool router built in [`crate::tools`], the one session
/// of this server process, and the engine slot the tools run jobs on.
#[derive(Clone)]
pub(crate) struct AkinoServer {
    tool_router: ToolRouter<Self>,
    /// The session the tools parse expressions in and run jobs against.
    pub(crate) state: Arc<Mutex<AppState>>,
    /// The engine the tool calls run jobs on.
    pub(crate) engine: Arc<Mutex<EngineSlot>>,
}

impl AkinoServer {
    /// Builds the handler with its tool router, session state and engine slot.
    pub(crate) fn new(state: Arc<Mutex<AppState>>, engine: Arc<Mutex<EngineSlot>>) -> Self {
        Self {
            tool_router: Self::tool_router(),
            state,
            engine,
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for AkinoServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("akinocas", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "AkinoCAS, a keyboard-first computer algebra system. Call tools/list to see the available tools.",
            )
    }
}

/// Runs the server on a dedicated current-thread runtime until stdin reaches EOF, returning the
/// process exit code: 0 on a clean quit, 1 on any error. `file`, when given, is validated and
/// loaded into the server's session before the runtime starts, so a bad path fails fast without
/// touching stdio. Engine jobs run on `source`.
pub(crate) fn run(file: Option<PathBuf>, source: EngineSource) -> i32 {
    let mut state = AppState::new();
    if let Some(path) = &file {
        // the session is validated up front so a bad file exits 1 before any protocol bytes are
        // written; diagnostics stay on stderr because stdout is the protocol channel
        match Session::load_from(path) {
            Ok(loaded) => {
                eprintln!(
                    "acas-mcp: loaded {} entries from {}",
                    loaded.entries().len(),
                    path.display()
                );
                state.session = loaded;
            }
            Err(err) => {
                eprintln!("acas-mcp: cannot load {}: {err}", path.display());
                return 1;
            }
        }
    }
    let slot = match build_slot(source) {
        Ok(slot) => slot,
        Err(message) => {
            eprintln!("acas-mcp: {message}");
            return 1;
        }
    };
    let engine = Arc::new(Mutex::new(slot));
    let server = AkinoServer::new(Arc::new(Mutex::new(state)), Arc::clone(&engine));
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("acas-mcp: cannot start the tokio runtime: {err}");
            return 1;
        }
    };
    let code = match runtime.block_on(serve(server)) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("acas-mcp: {err}");
            1
        }
    };
    write_record(&engine);
    code
}

/// Builds the engine slot of `source`: the worker command for a real worker (the runner itself
/// starts on the first engine job, see [`EngineSlot::Worker`]), or the scripted responses read
/// from the fake's script file. A script that cannot be read or parsed is a startup error, so a
/// bad script exits 1 before any protocol bytes are written.
fn build_slot(source: EngineSource) -> Result<EngineSlot, String> {
    match source {
        EngineSource::Worker(cmd) => Ok(EngineSlot::Worker {
            cmd,
            runner: None,
            error: None,
        }),
        EngineSource::Fake { script, record } => {
            let text = std::fs::read_to_string(&script)
                .map_err(|err| format!("cannot read {}: {err}", script.display()))?;
            let responses: Vec<EngineResponse> = serde_json::from_str(&text)
                .map_err(|err| format!("cannot parse {}: {err}", script.display()))?;
            Ok(EngineSlot::Fake(
                SyncRunner::new(FakeEngine::with_responses(responses)),
                record,
            ))
        }
    }
}

/// Writes the fake engine's recorded requests to its record path, when it has one; the pipe
/// tests read that file after the server quits. A failure is a stderr note only, so the exit
/// code stays the serve loop's.
fn write_record(engine: &Mutex<EngineSlot>) {
    let Ok(slot) = engine.lock() else {
        return;
    };
    if let EngineSlot::Fake(runner, Some(record)) = &*slot
        && let Ok(text) = serde_json::to_string(runner.engine().requests())
        && let Err(err) = std::fs::write(record, text)
    {
        eprintln!("acas-mcp: cannot write {}: {err}", record.display());
    }
}

/// Serves the handler over the stdio transport; Ok means the client closed the connection and
/// the service quit cleanly.
async fn serve(server: AkinoServer) -> Result<(), Box<dyn std::error::Error>> {
    // stdio_pipes drives the streams through the tokio IO reactor when both are FIFOs — the way
    // MCP clients launch stdio servers — and falls back to blocking stdio handles otherwise.
    let service = server.serve(rmcp::transport::stdio_pipes()).await?;
    service.waiting().await?;
    Ok(())
}
