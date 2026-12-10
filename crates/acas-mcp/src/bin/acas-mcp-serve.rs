//! Thin binary around the acas-mcp server, so the tests can spawn it as a process of its own.
//!
//! With `ACAS_MCP_FAKE` set to a JSON script file (and `ACAS_MCP_RECORD` to a path), the server
//! answers engine jobs from the script instead of a worker process and records every request.

use std::path::PathBuf;

fn main() {
    let code = match std::env::var("ACAS_MCP_FAKE") {
        Ok(script) => {
            let record = std::env::var("ACAS_MCP_RECORD").ok().map(PathBuf::from);
            acas_mcp::serve_stdio_with(
                None,
                acas_mcp::EngineSource::Fake {
                    script: PathBuf::from(script),
                    record,
                },
            )
        }
        Err(_) => acas_mcp::serve_stdio(None),
    };
    std::process::exit(code);
}
