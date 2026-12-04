//! The engine worker entry point (implementation-plan P4.4; ADR 0024 §5): the app's own
//! executable started with [`FLAG`] serves the symplex engine on stdin and stdout, and the app
//! starts it with [`command`].

use acas_engine::WorkerCommand;

/// The argument that makes the executable an engine worker.
pub const FLAG: &str = "--engine-worker";

/// Whether the process arguments (program name first, as `std::env::args()` gives them) ask for
/// an engine worker: the first argument after the program is [`FLAG`]. Any other arguments
/// start the app.
pub fn requested(args: impl IntoIterator<Item = String>) -> bool {
    let _ = args.into_iter();
    todo!("P4.4")
}

/// Serves `acas_symplex::SymplexEngine` on stdin and stdout until stdin closes. Returns the exit
/// code: 0 when stdin closed, 1 after an I/O error (written to stderr).
pub fn run() -> i32 {
    todo!("P4.4")
}

/// How the app starts its worker: this executable with [`FLAG`].
pub fn command() -> std::io::Result<WorkerCommand> {
    todo!("P4.4")
}
