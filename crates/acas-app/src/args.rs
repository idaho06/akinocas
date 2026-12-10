//! The command line, parsed with clap: `akinocas [FILE]` opens the session file, so the `.acas`
//! file association of the Windows installer works; `--version` and `--help` as usual; the hidden
//! `--engine-worker` is how the app starts its engine worker; `--eval <expr>` simplifies the
//! expression once and exits; `--mcp [FILE]` serves the MCP server on stdio — windowless with
//! `--headless` or without a display, otherwise with the window open and the server on a thread.

use std::path::PathBuf;

use clap::Parser;

/// AkinoCAS's command line.
#[derive(Clone, Debug, PartialEq, Eq, Parser)]
#[command(
    name = "akinocas",
    version,
    about = "AkinoCAS, a keyboard-first computer algebra system"
)]
pub struct Cli {
    /// The session file (`*.acas`) to open.
    pub file: Option<PathBuf>,
    /// Serve the engine on stdin and stdout instead of opening a window: the app starts its own
    /// worker process with it.
    #[arg(long, hide = true)]
    pub engine_worker: bool,
    /// Simplify the expression once, print the canonical result on stdout and exit; no window,
    /// no session file. Cannot be combined with `file`.
    #[arg(long, conflicts_with = "file")]
    pub eval: Option<String>,
    /// Serve the MCP server (LLM access) on stdio: with a display, the window opens too and the
    /// server runs on a thread against the window's session; with `FILE`, that session file is
    /// the server's session. Cannot be combined with `--eval`.
    #[arg(long, conflicts_with = "eval")]
    pub mcp: bool,
    /// With `--mcp`, force the windowless server even when a display exists.
    #[arg(long, requires = "mcp")]
    pub headless: bool,
}

impl Cli {
    /// Parses `args` (the program name first, as `std::env::args_os` gives them); an unknown
    /// flag, a second file, `--help` and `--version` are clap's errors, which `main` prints and
    /// exits with.
    pub fn from_args<I, T>(args: I) -> Result<Cli, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        Cli::try_parse_from(args)
    }
}
