//! The MCP server: the rmcp handler for one server process and the stdio loop that runs it.
//!
//! Invariant: stdout is the protocol channel, so only rmcp writes to it; diagnostics go to
//! stderr through the subscriber [`crate::serve_stdio`] installs.

use std::path::PathBuf;

use acas_session::Session;
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::router::tool::ToolRouter,
    model::{Implementation, ServerCapabilities, ServerConfig},
    tool_handler, tool_router,
};

/// The handler served over stdio. It owns the tool router, so `tools/call` dispatches through
/// it once tool methods are registered in the `#[tool_router]` impl.
#[derive(Clone)]
struct AkinoServer {
    tool_router: ToolRouter<Self>,
}

impl AkinoServer {
    /// Builds the handler with its tool router.
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }
}

impl Default for AkinoServer {
    fn default() -> Self {
        Self::new()
    }
}

/// The tool methods of the server; the router stays empty until tools are registered here.
#[tool_router(allow_empty)]
impl AkinoServer {}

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
/// loaded before the runtime starts, so a bad path fails fast without touching stdio.
pub(crate) fn run(file: Option<PathBuf>) -> i32 {
    if let Some(path) = &file {
        // the session is validated up front so a bad file exits 1 before any protocol bytes are
        // written; diagnostics stay on stderr because stdout is the protocol channel
        let loaded = std::fs::read_to_string(path)
            .map_err(|err| acas_session::FileError::Io(err.to_string()))
            .and_then(|text| Session::from_json(&text));
        match loaded {
            Ok(session) => {
                eprintln!(
                    "acas-mcp: loaded {} entries from {}",
                    session.entries().len(),
                    path.display()
                );
            }
            Err(err) => {
                eprintln!("acas-mcp: cannot load {}: {err}", path.display());
                return 1;
            }
        }
    }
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
    match runtime.block_on(serve()) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("acas-mcp: {err}");
            1
        }
    }
}

/// Serves the handler over the stdio transport; Ok means the client closed the connection and
/// the service quit cleanly.
async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    // stdio_pipes drives the streams through the tokio IO reactor when both are FIFOs — the way
    // MCP clients launch stdio servers — and falls back to blocking stdio handles otherwise.
    let service = AkinoServer::new()
        .serve(rmcp::transport::stdio_pipes())
        .await?;
    service.waiting().await?;
    Ok(())
}
