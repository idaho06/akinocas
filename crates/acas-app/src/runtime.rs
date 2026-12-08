//! The effect runtime (ADR 0026 §3, as amended by ADR 0027 §2; implementation-plan P6.7b,
//! P8.1d): applies an [`Action`] with `update()` and runs the effects it returns, in order,
//! until none are left. Engine jobs do NOT run here — [`Effect::RunEngine`] sends the job to
//! the engine thread (the engine answers on a later frame with [`Action::EngineDone`] or
//! [`Action::EngineUnavailable`], fed back through this same dispatch), and
//! [`Effect::CancelEngine`] sets the job's cancel token. [`Effect::WriteFile`] and
//! [`Effect::ReadFile`] do run here — they are plain file I/O, answered at once with
//! [`Action::FileWritten`]/[`Action::FileFailed`] and [`Action::FileRead`]/[`Action::FileFailed`].
//! Every other effect is returned to the caller: the app's text widgets own the caret, and the
//! clipboard, the window, the file dialog, the config directory and the plot's pictures (a
//! screenshot needs a real window) are the app's (P6.2c, P6.4, P8.1d, P8.2c, P8.4b, P8.5;
//! interaction.md §4, §5).

use std::collections::VecDeque;
use std::path::PathBuf;

use acas_commands::{Action, AppState, Effect, FilePurpose, Registry, update};

use crate::engine_host::EngineHost;

/// Applies `action` to `state` and runs the effects it returns, in order, until none are
/// left. Each [`Effect::RunEngine`] is submitted to `host` — which records the request and
/// times it on its clock — and answered later, as another action through this dispatch; when
/// the host is gone, the job is answered [`Action::EngineUnavailable`] at once. Each
/// [`Effect::CancelEngine`] sets that job's cancel token on the host. Each
/// [`Effect::WriteFile`] is written atomically and answered at once ([`write_answer`]), each
/// [`Effect::ReadFile`] read and answered at once ([`read_answer`]).
/// Every other effect is returned, in order, for the app itself to run: the caret, the
/// clipboard, the window, the file dialog, the config directory and the plot's pictures are the
/// app's (P6.2c, P6.4, P8.1d, P8.2c, P8.4b, P8.5; ADR 0029; interaction.md §4, §5).
pub(crate) fn dispatch(
    state: &mut AppState,
    registry: &Registry,
    host: &mut EngineHost,
    action: Action,
) -> Vec<Effect> {
    let mut app_effects = Vec::new();
    let mut queue = VecDeque::from(update(state, registry, action));
    while let Some(effect) = queue.pop_front() {
        match effect {
            Effect::RunEngine(job, request) => {
                if let Err(reason) = host.submit(job, request) {
                    queue.extend(update(
                        state,
                        registry,
                        Action::EngineUnavailable(job, reason),
                    ));
                }
            }
            Effect::CancelEngine(job) => host.cancel(job),
            Effect::WriteFile {
                path,
                text,
                purpose,
            } => {
                let answer = write_answer(purpose, path, text.as_bytes());
                queue.extend(update(state, registry, answer));
            }
            Effect::ReadFile(path) => {
                let answer = read_answer(path);
                queue.extend(update(state, registry, answer));
            }
            other => app_effects.push(other),
        }
    }
    app_effects
}

/// Writes `bytes` to `path` atomically and returns the answer for `update()`:
/// [`Action::FileWritten`], or [`Action::FileFailed`] with the error's message (ADR 0029 §16).
pub(crate) fn write_answer(purpose: FilePurpose, path: PathBuf, bytes: &[u8]) -> Action {
    match acas_session::write_atomic(&path, bytes) {
        Ok(()) => Action::FileWritten(purpose, path),
        Err(error) => Action::FileFailed(purpose, path, error.to_string()),
    }
}

/// Reads `path` as text and returns the answer for `update()`: [`Action::FileRead`], or
/// [`Action::FileFailed`] with purpose [`FilePurpose::Open`] and the error's message — how
/// [`Effect::ReadFile`] is answered here, and how a session file given on the command line is
/// read on the app's first frame (implementation-plan P9.3b; ADR 0031 §8).
pub(crate) fn read_answer(path: PathBuf) -> Action {
    match std::fs::read_to_string(&path) {
        Ok(text) => Action::FileRead(path, text),
        Err(error) => Action::FileFailed(FilePurpose::Open, path, error.to_string()),
    }
}
