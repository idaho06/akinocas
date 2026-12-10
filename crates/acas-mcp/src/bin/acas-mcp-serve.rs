//! Thin binary around [`acas_mcp::serve_stdio`], so the handshake tests can spawn the server as a
//! process of its own.

fn main() {
    std::process::exit(acas_mcp::serve_stdio(None));
}
