//! The command line (implementation-plan P9.3b; ADR 0031 §8), parsed with clap (the owner's
//! choice, 2026-12-08): `akinocas [FILE]` opens the session file, so the `.acas` file
//! association of the Windows installer works; `--version` and `--help` as usual; the hidden
//! `--engine-worker` is how the app starts its engine worker (P4.4).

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
    /// worker process with it (P4.4).
    #[arg(long, hide = true)]
    pub engine_worker: bool,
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
        let _ = args.into_iter();
        todo!("P9.3b: parse with clap")
    }
}
