//! AkinoCAS's MCP server: `akinocas --mcp` speaks the Model Context Protocol over stdio, with one
//! stateful session per server process.

mod server;

use std::path::PathBuf;

/// Serves MCP over stdin/stdout until the client disconnects. `file`, when given, is the session
/// file the server validates and loads before serving. Returns the process exit code.
pub fn serve_stdio(file: Option<PathBuf>) -> i32 {
    // stdout carries the JSON-RPC protocol, so logs go to stderr only; try_init leaves an
    // already installed subscriber in charge instead of failing.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
    // rmcp drives stdin/stdout through tokio, so the service runs on a dedicated thread with its
    // own current-thread runtime; this call stays a plain blocking function for any caller.
    match std::thread::spawn(move || server::run(file)).join() {
        Ok(exit_code) => exit_code,
        Err(_) => {
            eprintln!("acas-mcp: the server thread panicked");
            1
        }
    }
}
