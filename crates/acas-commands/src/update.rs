//! `update()`: the app logic (architecture rule 3).

use acas_expr::Expr;
use acas_expr::parser::{Input, parse_input};
use acas_session::Provenance;

use crate::action::Action;
use crate::effect::Effect;
use crate::registry::Registry;
use crate::run;
use crate::spec::{Applicability, CommandId, CommandSpec, Mode};
use crate::state::AppState;

/// The engine time limit of every request, in milliseconds (ADR 0024: 30 s; a preference
/// from P8.2).
pub const DEFAULT_TIME_LIMIT_MS: u64 = 30_000;

/// Applies `action` to `state` and returns the effects for the runtime.
///
/// `Run(id)` first clears the message. Then:
/// - an unknown id sets the message `unknown command <id>`;
/// - a command whose applicability fails sets `<Name>: no entry highlighted` (no highlight),
///   `<Name>: the entry is a comment` (a comment where an expression is needed) or
///   `<Name>: not a relation`, and does nothing else;
/// - `author.start` enters Author mode;
/// - `author.accept`: a blank line returns to Home; a line that parses with the session's
///   parse context is appended (input kept, provenance Authored), highlighted and cleared,
///   and the mode returns to Home; a line that does not parse stays, in Author mode (the
///   author line shows the error);
/// - `author.cancel` clears the line and returns to Home;
/// - `nav.prev`/`next`/`first`/`last` move the highlight by position, clamped to the entries;
///   with no highlight they start from the last entry; with no entries nothing is highlighted;
/// - `entry.delete` deletes the highlighted entry and highlights the entry now at its
///   position, else the new last entry, else nothing;
/// - `edit.undo`/`edit.redo` undo or redo (the message says `Nothing to undo` /
///   `Nothing to redo` when there is nothing); a highlight whose entry no longer exists moves
///   to the last entry;
/// - **engine commands** (P5.3b) on the highlighted entry, with the form defaults (ADR 0026 §2):
///   `algebra.simplify` (Trigonometry Auto, Logarithm Auto, Branch Principal),
///   `algebra.expand` (all variables), `algebra.factor` (Rational, all variables),
///   `algebra.approximate` (6 digits), `algebra.check`, and `algebra.solve` (a vector, a
///   system, solves for all its variables; anything else for [`crate::preferred_variable`], or
///   all when it has none). Each gives one [`Effect::RunEngine`] with a new job id, the
///   session's definitions ([`crate::env_from`]), its settings ([`crate::eval_settings`]) and
///   [`DEFAULT_TIME_LIMIT_MS`]; the job becomes the pending one (a newer job replaces it). An
///   assumption that does not parse sets `<Name>(#n): <error>` and runs nothing;
/// - `author.accept` of `expr =` (a trailing `=`, R1) clears the line, returns to Home and runs
///   Simplify on `expr`; when it is done, `expr = result` is appended as typed (input kept,
///   provenance Authored) and highlighted, and an error sets `Simplify: <error>`;
/// - `author.accept_simplify` accepts the line, then simplifies the new entry as `S` would;
/// - `EngineDone(job, response)` for any job but the pending one changes nothing. For the
///   pending job: each result is appended (no input) with provenance `Command { command, inputs:
///   [the source entry], selection: None, args, settings: the session's }` and the last one is
///   highlighted (derive-reference §2c check 16); a note goes to the message (Check's reason,
///   Solve's `No solutions found`); an error sets `<Name>(#n): <error>` with the source's
///   current position (`#?` when it is gone). Arguments are recorded as ADR 0026 §9 says:
///   choices as their label (`Text("Rational")`), digits as `Int`, a variable list as
///   `Text` of the names joined by `,` (empty for all);
/// - any other command not implemented yet sets `<Name>: not available yet` (ADR 0026 §11).
pub fn update(state: &mut AppState, registry: &Registry, action: Action) -> Vec<Effect> {
    match action {
        Action::EngineDone(job, response) => run::engine_done(state, registry, job, response),
        Action::Run(id) => {
            state.message = None;
            run_id(state, registry, &id)
        }
    }
}

/// `Run(id)`: looks the command up and applies it (see [`update`]); the message is cleared
/// already.
fn run_id(state: &mut AppState, registry: &Registry, id: &CommandId) -> Vec<Effect> {
    let Some(spec) = registry.get(id.as_str()) else {
        state.message = Some(format!("unknown command {}", id.as_str()));
        return Vec::new();
    };
    if let Some(refusal) = applicability_refusal(state, spec) {
        state.message = Some(refusal);
        return Vec::new();
    }
    if run::is_engine_command(id.as_str()) {
        let Some(expr) = highlighted_expr(state) else {
            return Vec::new();
        };
        return run::run_command(state, spec, &expr);
    }
    match id.as_str() {
        "author.start" => start_author(state),
        "author.accept" => return accept_author(state, registry),
        "author.accept_simplify" => return accept_simplify(state, registry),
        "author.cancel" => cancel_author(state),
        "nav.prev" | "nav.next" | "nav.first" | "nav.last" => navigate(state, id.as_str()),
        "entry.delete" => delete_highlighted(state),
        "edit.undo" => undo(state),
        "edit.redo" => redo(state),
        _ => state.message = Some(format!("{}: not available yet", spec.name)),
    }
    Vec::new()
}

/// The highlighted entry's expression, if it has one.
fn highlighted_expr(state: &AppState) -> Option<Expr> {
    state
        .highlight
        .and_then(|id| state.session.get(id))
        .and_then(|entry| entry.expr().cloned())
}

// ---------------------------------------------------------------- applicability

/// The refusal message when `spec` does not apply to the highlighted entry, or `None` when it
/// does (`Always` commands apply to anything).
fn applicability_refusal(state: &AppState, spec: &CommandSpec) -> Option<String> {
    if spec.applies_to == Applicability::Always {
        return None;
    }
    let Some(entry) = state.highlight.and_then(|id| state.session.get(id)) else {
        return Some(format!("{}: no entry highlighted", spec.name));
    };
    if spec.applies_to == Applicability::NeedsEntry {
        return None;
    }
    let Some(expr) = entry.expr() else {
        return Some(format!("{}: the entry is a comment", spec.name));
    };
    if spec.applies_to == Applicability::NeedsRelation
        && !matches!(expr, Expr::Node(head, _) if head.is_relation())
    {
        return Some(format!("{}: not a relation", spec.name));
    }
    None
}

// ---------------------------------------------------------------- the author line

/// `author.start`: enters Author mode.
fn start_author(state: &mut AppState) {
    state.mode = Mode::Author;
}

/// `author.accept`: a blank line returns to Home; a line that parses with the session's parse
/// context is appended (input kept, provenance Authored), highlighted and cleared, and the mode
/// returns to Home; a line that does not parse stays, in Author mode. A trailing `=` (R1) clears
/// the line, returns to Home and starts a Simplify job of the expression before it; its effects
/// are returned.
fn accept_author(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    if state.author.trim().is_empty() {
        state.mode = Mode::Home;
        return Vec::new();
    }
    let text = state.author.clone();
    match parse_input(&text, &state.session.parse_context()) {
        Ok(Input::Expr(expr)) => {
            let id = state.session.append(expr, Some(text), Provenance::Authored);
            state.highlight = Some(id);
            state.author.clear();
            state.mode = Mode::Home;
            Vec::new()
        }
        Ok(Input::Guess(expr)) => {
            state.author.clear();
            state.mode = Mode::Home;
            run::start_guess(state, registry, expr, text)
        }
        Err(_) => Vec::new(),
    }
}

/// `author.accept_simplify`: accepts the line, then simplifies the new entry as `S` would;
/// a trailing `=`'s job is returned as it is.
fn accept_simplify(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let before = state.session.entries().len();
    let effects = accept_author(state, registry);
    if !effects.is_empty() || state.session.entries().len() == before {
        return effects;
    }
    let Some(expr) = highlighted_expr(state) else {
        return Vec::new();
    };
    let Some(spec) = registry.get("algebra.simplify") else {
        return Vec::new();
    };
    run::run_command(state, spec, &expr)
}

/// `author.cancel`: clears the line and returns to Home.
fn cancel_author(state: &mut AppState) {
    state.author.clear();
    state.mode = Mode::Home;
}

// ---------------------------------------------------------------- navigation

/// `nav.prev`/`next`/`first`/`last` (`id`): moves the highlight by 1-based position, clamped to
/// `1..=len`; with no highlight the current position is the last entry; with no entries nothing
/// is highlighted.
fn navigate(state: &mut AppState, id: &str) {
    let len = state.session.entries().len();
    if len == 0 {
        state.highlight = None;
        return;
    }
    let current = state.highlighted_position().unwrap_or(len);
    let target = match id {
        "nav.prev" => current.saturating_sub(1).max(1),
        "nav.next" => (current + 1).min(len),
        "nav.first" => 1,
        "nav.last" => len,
        _ => return,
    };
    state.highlight = state.session.by_position(target).map(|entry| entry.id);
}

// ---------------------------------------------------------------- delete, undo, redo

/// `entry.delete`: deletes the highlighted entry; the highlight moves to the entry now at its
/// position, else the new last entry, else nothing.
fn delete_highlighted(state: &mut AppState) {
    let Some(id) = state.highlight else {
        return;
    };
    let Some(position) = state.session.position_of(id) else {
        return;
    };
    if state.session.delete(id).is_err() {
        return;
    }
    let target = position.min(state.session.entries().len());
    state.highlight = state.session.by_position(target).map(|entry| entry.id);
}

/// `edit.undo`: undoes the last change, saying so when there is none; a highlight whose entry
/// no longer exists moves to the last entry.
fn undo(state: &mut AppState) {
    if !state.session.undo() {
        state.message = Some("Nothing to undo".to_string());
    }
    repair_highlight(state);
}

/// `edit.redo`: redoes the last undone change, saying so when there is none; a highlight whose
/// entry no longer exists moves to the last entry.
fn redo(state: &mut AppState) {
    if !state.session.redo() {
        state.message = Some("Nothing to redo".to_string());
    }
    repair_highlight(state);
}

/// Moves a highlight whose entry no longer exists to the last entry (`None` when there are no
/// entries).
fn repair_highlight(state: &mut AppState) {
    if state
        .highlight
        .is_some_and(|id| state.session.get(id).is_none())
    {
        state.highlight = state.session.entries().last().map(|entry| entry.id);
    }
}
