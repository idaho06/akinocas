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
    args.into_iter().nth(1).is_some_and(|arg| arg == FLAG)
}

/// Serves `acas_symplex::SymplexEngine` on stdin and stdout until stdin closes. Returns the exit
/// code: 0 when stdin closed, 1 after an I/O error (written to stderr).
pub fn run() -> i32 {
    match acas_engine::serve(
        acas_symplex::SymplexEngine::new(),
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    ) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("engine worker: {e}");
            1
        }
    }
}

/// How the app starts its worker: this executable with [`FLAG`].
pub fn command() -> std::io::Result<WorkerCommand> {
    Ok(WorkerCommand {
        program: std::env::current_exe()?,
        args: vec![FLAG.to_owned()],
    })
}
