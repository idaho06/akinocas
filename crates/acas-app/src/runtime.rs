//! The effect runtime (ADR 0026 §3, as amended by ADR 0027 §2; implementation-plan P6.7b):
//! applies an [`Action`] with `update()` and runs the effects it returns, in order, until none
//! are left. Engine jobs do NOT run here — [`Effect::RunEngine`] sends the job to the engine
//! thread (the engine answers on a later frame with [`Action::EngineDone`] or
//! [`Action::EngineUnavailable`], fed back through this same dispatch), and
//! [`Effect::CancelEngine`] sets the job's cancel token. The remaining effects —
//! [`AppEffect`]: [`Effect::InsertText`], [`Effect::CopyText`] and [`Effect::Quit`] — are
//! returned to the caller: the app's text widgets own the caret, the clipboard and the window
//! are the app's (P6.2c, P6.4; interaction.md §4, §5).

use std::collections::VecDeque;

use acas_commands::{Action, AppState, Effect, Registry, update};

use crate::engine_host::EngineHost;

/// One effect the runtime leaves to the app itself: the engine effects run here, these come
/// back to the caller in order (implementation-plan P6.4; ADR 0027 §4; interaction.md §4, §5).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AppEffect {
    /// Insert this text at the caret of the author line or the focused form field — the app's
    /// text widget owns the caret (ADR 0027 consequences; F3/F4).
    InsertText(String),
    /// Put this text on the clipboard (Edit ▸ Copy as text / LaTeX).
    CopyText(String),
    /// Close the app window (File ▸ Quit).
    Quit,
}

/// Applies `action` to `state` and runs the effects it returns, in order, until none are
/// left. Each [`Effect::RunEngine`] is submitted to `host` — which records the request and
/// times it on its clock — and answered later, as another action through this dispatch; when
/// the host is gone, the job is answered [`Action::EngineUnavailable`] at once. Each
/// [`Effect::CancelEngine`] sets that job's cancel token on the host. Returns the effects the
/// app itself runs: every [`Effect::InsertText`]'s text (the form panel (P6.2c) and the author
/// line's text widget own the caret, so inserting at it is the app's, not this loop's —
/// interaction.md §5), every [`Effect::CopyText`]'s text for the clipboard, and
/// [`Effect::Quit`] to close the window.
pub(crate) fn dispatch(
    state: &mut AppState,
    registry: &Registry,
    host: &mut EngineHost,
    action: Action,
) -> Vec<AppEffect> {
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
            Effect::InsertText(text) => app_effects.push(AppEffect::InsertText(text)),
            Effect::CopyText(text) => app_effects.push(AppEffect::CopyText(text)),
            Effect::Quit => app_effects.push(AppEffect::Quit),
            // The file effects reach the app in P8.1d.
            Effect::ChooseFile(_)
            | Effect::WriteFile { .. }
            | Effect::ReadFile(_)
            | Effect::SaveRecent(_) => {}
        }
    }
    app_effects
}
