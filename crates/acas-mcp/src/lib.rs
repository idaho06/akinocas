//! AkinoCAS's MCP server: `akinocas --mcp` speaks the Model Context Protocol over stdio, with one
//! stateful session per server process.

/// Serves MCP over stdin/stdout until the client disconnects. Returns the process exit code.
pub fn serve_stdio() -> i32 {
    todo!()
}
