//! Logging for the app binary: one global `tracing` subscriber on stderr with a `RUST_LOG`
//! filter.
//!
//! The `--engine-worker` and `--mcp` modes speak a line protocol on stdout, so every log
//! goes to stderr. With `RUST_LOG` unset the default level is WARN, so a normal run prints
//! nothing.

use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

/// Installs the global stderr subscriber: `RUST_LOG` is the filter (WARN when it is unset
/// or unparsable), ansi stays off, and the `tracing-log` bridge turns `log` records (eframe,
/// wgpu) into events. An already installed subscriber stays in charge, so the `Err` of
/// `try_init` is ignored.
pub fn init() {
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::builder()
                .with_default_directive(LevelFilter::WARN.into())
                .from_env_lossy(),
        )
        .try_init();
}
