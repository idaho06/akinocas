//! The MCP server: the rmcp handler for one server process and the stdio loop that runs it.
//!
//! Invariant: stdout is the protocol channel, so only rmcp writes to it; diagnostics go to
//! stderr through the subscriber [`crate::serve_stdio`] installs.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    mpsc::{Receiver, Sender},
};

use acas_commands::{
    Action, AppState, Effect, McpReply, McpRequest, McpRequestKind, Registry, ReplyTx, update,
};
use acas_engine::{
    CancelToken, Engine, EngineError, EngineRequest, EngineResponse, FakeEngine, ProcessRunner,
    SyncRunner, WorkerCommand,
};
use acas_session::Session;
use rmcp::{
    Peer, RoleServer, ServerHandler, ServiceExt,
    handler::server::router::tool::ToolRouter,
    model::{
        ErrorData, GetPromptRequestParams, GetPromptResponse, GetPromptResult, Implementation,
        ListPromptsResult, ListResourcesResult, PaginatedRequestParams, Prompt, PromptMessage,
        ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource,
        ResourceContents, ResourceUpdatedNotificationParam, Role, ServerCapabilities, ServerConfig,
        SubscribeRequestParams, UnsubscribeRequestParams,
    },
    service::RequestContext,
    tool_handler,
};

use crate::EngineSource;
use crate::content;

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

/// How the server answers a tool call: headless, the server owns the session and the engine
/// itself; windowed, the call is forwarded to the app over a channel.
#[derive(Clone)]
pub(crate) enum Backend {
    /// The server process owns everything: one session, one engine slot.
    Headless(Headless),
    /// The windowed app drains the requests and answers on each request's reply channel.
    Windowed(Sender<McpRequest>),
}

/// The headless backend: the session, the command registry and the engine slot one server
/// process runs on its own.
#[derive(Clone)]
pub(crate) struct Headless {
    /// The session the requests are applied to.
    state: Arc<Mutex<AppState>>,
    /// The command registry `update()` runs against.
    registry: Arc<Registry>,
    /// The engine the started jobs run on.
    engine: Arc<Mutex<EngineSlot>>,
}

impl Headless {
    /// Applies one MCP request in-process and returns its reply: `update()` runs the request,
    /// the returned engine effects run on the slot — each answer fed back as an
    /// `EngineDone` — and the reply is read from the request's channel. `cancel` stops a
    /// running job when it is set.
    pub(crate) fn call(&self, kind: McpRequestKind, cancel: &CancelToken) -> McpReply {
        let (tx, rx) = std::sync::mpsc::channel();
        let Ok(mut state) = self.state.lock() else {
            return McpReply::Text(Err("the session state is unavailable".to_owned()));
        };
        let mut effects = update(
            &mut state,
            &self.registry,
            Action::Mcp(McpRequest {
                kind,
                reply: ReplyTx(Arc::new(tx)),
            }),
        );
        loop {
            let mut run = None;
            for effect in effects.drain(..) {
                match effect {
                    Effect::RunEngine(job, request) => run = Some((job, request)),
                    // An MCP request only ever cancels the pending job: set the token the
                    // engine job polls.
                    Effect::CancelEngine(_) => cancel.cancel(),
                    // MCP requests produce no other effects; anything else is ignored.
                    _ => {}
                }
            }
            let Some((job, request)) = run else {
                break;
            };
            let response = match self.engine.lock() {
                Ok(mut slot) => slot.run(&request, cancel),
                Err(_) => Err(EngineError::Internal(
                    "the engine slot is unavailable".to_owned(),
                )),
            };
            effects = update(
                &mut state,
                &self.registry,
                Action::EngineDone(job, response),
            );
        }
        // A closed channel means nobody answered the request (it was dropped mid-flight).
        rx.recv().unwrap_or_else(|_| {
            McpReply::Text(Err(
                "the request was dropped before it was answered".to_owned()
            ))
        })
    }

    /// The session's current revision: the counter the entries-update notification watches — a
    /// tool call that moved it changed the session.
    pub(crate) fn revision(&self) -> u64 {
        self.state
            .lock()
            .map(|state| state.session.revision())
            .unwrap_or(0)
    }
}

/// The handler served over stdio: the tool router built in the `tools` module, and the backend
/// every tool call goes through.
#[derive(Clone)]
pub struct AkinoServer {
    tool_router: ToolRouter<Self>,
    /// Where the tool calls are answered: in-process (headless) or by the app (windowed).
    pub(crate) backend: Backend,
    /// The resource URIs the client subscribed to with `resources/subscribe`.
    subscriptions: Arc<Mutex<HashSet<String>>>,
    /// The peer of the running service, set once it serves; out-of-band notifications go through
    /// it.
    peer: Arc<Mutex<Option<Peer<RoleServer>>>>,
    /// Windowed mode's app→server channel: the app sends one ping per session change.
    notify_rx: Arc<Mutex<Option<Receiver<()>>>>,
}

impl AkinoServer {
    /// Builds the handler with its tool router and the backend the tool calls go through.
    pub(crate) fn new(backend: Backend) -> Self {
        Self {
            tool_router: Self::tool_router(),
            backend,
            subscriptions: Arc::new(Mutex::new(HashSet::new())),
            peer: Arc::new(Mutex::new(None)),
            notify_rx: Arc::new(Mutex::new(None)),
        }
    }

    /// Builds the handler with the windowed backend: every tool call is sent as an
    /// [`McpRequest`] on `requests`.
    pub(crate) fn windowed(requests: Sender<McpRequest>) -> Self {
        Self::windowed_with_notify(requests, None)
    }

    /// Builds the windowed handler with the app→server ping channel: `notify`, when given, is
    /// drained once the service runs and turns pings into update notifications.
    pub(crate) fn windowed_with_notify(
        requests: Sender<McpRequest>,
        notify: Option<Receiver<()>>,
    ) -> Self {
        let server = Self::new(Backend::Windowed(requests));
        if let Ok(mut slot) = server.notify_rx.lock() {
            *slot = notify;
        }
        server
    }

    /// Sends `notifications/resources/updated` for the entries resource when the client
    /// subscribed to it and the peer is known; a send failure is ignored.
    pub(crate) async fn notify_entries_changed(&self) {
        let subscribed = self
            .subscriptions
            .lock()
            .map(|set| set.contains(content::ENTRIES_URI))
            .unwrap_or(false);
        if !subscribed {
            return;
        }
        let peer = self.peer.lock().ok().and_then(|slot| slot.clone());
        if let Some(peer) = peer {
            let _ = peer
                .notify_resource_updated(ResourceUpdatedNotificationParam::new(
                    content::ENTRIES_URI,
                ))
                .await;
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for AkinoServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_resources_subscribe()
                .enable_prompts()
                .build(),
        )
        .with_server_info(Implementation::new("akinocas", env!("CARGO_PKG_VERSION")))
        .with_instructions(content::INSTRUCTIONS)
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(vec![
            Resource::new(content::SYNTAX_URI, "Input syntax")
                .with_description(
                    "AkinoCAS's input syntax: numbers, names, operators, functions, #n entry references, definitions.",
                )
                .with_mime_type("text/markdown"),
            Resource::new(content::ENTRIES_URI, "Session entries")
                .with_description(
                    "The session's entries as a JSON array of their `#n` lines; subscribe for `notifications/resources/updated` on every change.",
                )
                .with_mime_type("application/json"),
        ]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if request.uri == content::SYNTAX_URI {
            Ok(ReadResourceResult::new(vec![ResourceContents::text(
                content::SYNTAX_TEXT.as_str(),
                content::SYNTAX_URI,
            )])
            .into())
        } else if request.uri == content::ENTRIES_URI {
            // The live entries list goes through the backend like the `entries` tool, and the
            // reply's lines become the JSON array body (an empty list is the empty string,
            // which encodes as `[]`).
            let reply = self.dispatch(&context, McpRequestKind::Entries).await?;
            let body = match reply {
                McpReply::Text(Ok(list)) => {
                    serde_json::to_string(&list.lines().collect::<Vec<_>>()).map_err(|err| {
                        ErrorData::internal_error(format!("cannot encode the entries: {err}"), None)
                    })?
                }
                McpReply::Text(Err(err)) => return Err(ErrorData::internal_error(err, None)),
                _ => {
                    return Err(ErrorData::internal_error(
                        "the entries request did not answer with a text list",
                        None,
                    ));
                }
            };
            Ok(
                ReadResourceResult::new(vec![ResourceContents::text(body, content::ENTRIES_URI)])
                    .into(),
            )
        } else {
            Err(unknown_name("resource", &request.uri))
        }
    }

    #[allow(deprecated)]
    async fn subscribe(
        &self,
        request: SubscribeRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), ErrorData> {
        if request.uri == content::ENTRIES_URI || request.uri == content::SYNTAX_URI {
            if let Ok(mut subscriptions) = self.subscriptions.lock() {
                subscriptions.insert(request.uri);
            }
            Ok(())
        } else {
            Err(unknown_name("resource", &request.uri))
        }
    }

    #[allow(deprecated)]
    async fn unsubscribe(
        &self,
        request: UnsubscribeRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), ErrorData> {
        if request.uri == content::ENTRIES_URI || request.uri == content::SYNTAX_URI {
            if let Ok(mut subscriptions) = self.subscriptions.lock() {
                subscriptions.remove(&request.uri);
            }
            Ok(())
        } else {
            Err(unknown_name("resource", &request.uri))
        }
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        Ok(ListPromptsResult::with_all_items(vec![Prompt::new(
            content::START_SESSION,
            Some(
                "Start an AkinoCAS session: list the entries, then append, define and simplify step by step.",
            ),
            None,
        )]))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        if request.name == content::START_SESSION {
            Ok(GetPromptResult::new(vec![PromptMessage::new_text(
                Role::User,
                content::START_SESSION_TEXT,
            )])
            .into())
        } else {
            Err(unknown_name("prompt", &request.name))
        }
    }
}

/// The error for a resource or prompt name the server does not serve.
fn unknown_name(kind: &str, name: &str) -> ErrorData {
    ErrorData::invalid_params(format!("unknown {kind} \"{name}\""), None)
}

/// Runs the headless server on a dedicated current-thread runtime until stdin reaches EOF,
/// returning the process exit code: 0 on a clean quit, 1 on any error. `file`, when given, is
/// validated and loaded into the server's session before the runtime starts, so a bad path
/// fails fast without touching stdio. Engine jobs run on `source`.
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
    let server = AkinoServer::new(Backend::Headless(Headless {
        state: Arc::new(Mutex::new(state)),
        registry: Arc::new(Registry::builtin()),
        engine: Arc::clone(&engine),
    }));
    let code = exit_code(serve_blocking(server));
    write_record(&engine);
    code
}

/// Runs the windowed server on a dedicated current-thread runtime until stdin reaches EOF,
/// returning the process exit code: 0 on a clean quit, 1 on any error. Every tool call goes
/// out on `requests` for the app to drain with `update()`.
pub(crate) fn run_windowed(requests: Sender<McpRequest>) -> i32 {
    exit_code(serve_blocking(AkinoServer::windowed(requests)))
}

/// Serves `server` over the stdio transport on a fresh current-thread runtime, blocking until
/// the client disconnects; the serve loop shared by the headless and the windowed modes.
fn serve_blocking(server: AkinoServer) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(serve(server))
}

/// The process exit code of a serve result: 0 on a clean quit, 1 on any error (a stderr note).
fn exit_code(result: Result<(), Box<dyn std::error::Error + Send + Sync>>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("acas-mcp: {err}");
            1
        }
    }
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
async fn serve(server: AkinoServer) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // stdio_pipes drives the streams through the tokio IO reactor when both are FIFOs — the way
    // MCP clients launch stdio servers — and falls back to blocking stdio handles otherwise.
    let wiring = server.clone();
    let service = server.serve(rmcp::transport::stdio_pipes()).await?;
    wire_notifications(&wiring, service.peer().clone());
    service.waiting().await?;
    Ok(())
}

/// Wires `server`'s notification plumbing to a running service: remembers the `peer`, and when
/// a notify receiver is set (windowed mode), spawns the task that turns the app's session-change
/// pings into `notifications/resources/updated` for subscribed clients.
pub(crate) fn wire_notifications(server: &AkinoServer, peer: Peer<RoleServer>) {
    if let Ok(mut slot) = server.peer.lock() {
        *slot = Some(peer);
    }
    let notify = server
        .notify_rx
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());
    let Some(rx) = notify else {
        return;
    };
    let server = server.clone();
    tokio::spawn(async move {
        let (ping_tx, mut ping_rx) = tokio::sync::mpsc::channel::<()>(64);
        tokio::task::spawn_blocking(move || {
            while rx.recv().is_ok() && ping_tx.blocking_send(()).is_ok() {}
        });
        while ping_rx.recv().await.is_some() {
            server.notify_entries_changed().await;
        }
    });
}
