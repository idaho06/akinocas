//! `update()`: the app logic (architecture rule 3).

use acas_expr::Expr;
use acas_expr::parser::{Input, parse_input};
use acas_session::{EntryId, Provenance};

use crate::action::Action;
use crate::args::default_args;
use crate::build;
use crate::effect::Effect;
use crate::registry::Registry;
use crate::run;
use crate::spec::{Applicability, CommandId, CommandKind, CommandSpec, Mode};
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
/// - **building commands** (the Calculus and Matrix menus; P5.3c, ADR 0026 §8) on the
///   highlighted expression `f`, with the variable `v` = [`crate::preferred_variable`] of `f`
///   (`x` when `f` has none) and the form defaults (ADR 0026 §2): `diff(f, v, 1)`,
///   `int(f, v)`, `lim(f, v, 0)` (both sides), `taylor(f, v, 0, 5)`, `sum(f, v, 1, n)`,
///   `prod(f, v, 1, n)`, `det(f)`, `f^(-1)`, `transpose(f)`, `eigenvalues(f)`, `row_reduce(f)`.
///   Each appends the built node at once — no input, provenance `Command { command, inputs:
///   [the highlighted entry], selection: None, args, settings }`, highlighted — with no engine
///   job (D20) and no effects; the recorded arguments are ADR 0026 §9's (`var` as `Text`,
///   `order`/`degree` as `Int`, `point`/`lower`/`upper` as `Expr`, `direction` as
///   `Text("Both")`; blank bounds are not recorded; the matrix commands record none);
/// - `entry.reevaluate` appends a new entry and never changes one (ADR 0021 §3): a typed entry
///   is parsed again from its input with the session's current parse context and appended as
///   typed with the same input (a trailing `=` starts a guess job as `author.accept` does; a
///   parse error sets `Reevaluate: <error>`); a command's entry runs the same command again on
///   its source entry's current expression — an engine command starts a job, a building command
///   appends at once — and when the source entry is gone the message is
///   `Reevaluate: the input entry is gone`;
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
///   `Text` of the names joined by `,` (empty for all). A response with neither results nor a
///   note sets `<Name>(#n): the engine gave no result`;
/// - `EngineUnavailable(job, reason)` for the pending job sets `<Name>(#n): engine not
///   available: <reason>` (`Simplify: …` for a trailing `=`) and appends nothing;
/// - any other command not implemented yet sets `<Name>: not available yet` (ADR 0026 §11).
pub fn update(state: &mut AppState, registry: &Registry, action: Action) -> Vec<Effect> {
    match action {
        Action::EngineDone(job, response) => run::engine_done(state, registry, job, response),
        Action::EngineUnavailable(job, reason) => {
            run::engine_unavailable(state, registry, job, &reason)
        }
        Action::Run(id) => {
            state.message = None;
            run_id(state, registry, &id)
        }
    }
}

/// `Run(id)`: looks the command up and applies it (see [`update`]); the message is cleared
/// already. A math command (anything but an App command) goes through [`apply_command`] first;
/// when that returns `None` — the command is not an engine or building command — the App match
/// below runs (or sets `<Name>: not available yet`).
fn run_id(state: &mut AppState, registry: &Registry, id: &CommandId) -> Vec<Effect> {
    let Some(spec) = registry.get(id.as_str()) else {
        state.message = Some(format!("unknown command {}", id.as_str()));
        return Vec::new();
    };
    if let Some(refusal) = applicability_refusal(state, spec) {
        state.message = Some(refusal);
        return Vec::new();
    }
    if spec.kind != CommandKind::App
        && let Some(expr) = highlighted_expr(state)
        && let Some(effects) = apply_command(state, spec, expr)
    {
        return effects;
    }
    match id.as_str() {
        "author.start" => start_author(state),
        "author.accept" => return accept_author(state, registry),
        "author.accept_simplify" => return accept_simplify(state, registry),
        "author.cancel" => cancel_author(state),
        "nav.prev" | "nav.next" | "nav.first" | "nav.last" => navigate(state, id.as_str()),
        "entry.delete" => delete_highlighted(state),
        "entry.reevaluate" => return reevaluate(state, registry),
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

/// Applies the math command `spec` to `expr` (the highlighted entry's expression), exactly as
/// `Run(id)` would, with the spec the caller already has: computes the command's default
/// arguments from its [`ArgSpec`](crate::spec::ArgSpec)s, then decodes them — an engine command
/// (`run::command_op`) starts a job recording them, a building command (`build::build_expr`)
/// appends the built node at once recording them. Returns `None` when `spec` is neither, so
/// `run_id` falls through to the App commands.
fn apply_command(state: &mut AppState, spec: &CommandSpec, expr: Expr) -> Option<Vec<Effect>> {
    let args = default_args(spec, &expr);
    let mut target = Some(expr);
    if let Some(op) = run::command_op(spec.id.as_str(), &mut target, &args) {
        return Some(run::run_op(state, spec, op, args));
    }
    if let Some(built) = build::build_expr(spec.id.as_str(), &mut target, &args) {
        if let Some(source) = state.highlight {
            state.append_command(built, &spec.id, vec![source], args);
        }
        return Some(Vec::new());
    }
    None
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
            let Some(spec) = registry.get(run::SIMPLIFY_ID) else {
                return Vec::new();
            };
            run::start_guess(state, spec, expr, text)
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
    let Some(spec) = registry.get(run::SIMPLIFY_ID) else {
        return Vec::new();
    };
    apply_command(state, spec, expr).unwrap_or_default()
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

// ---------------------------------------------------------------- re-evaluate

/// The message `entry.reevaluate` sets when a command's input entry is gone (ADR 0021 §3).
const REEVALUATE_GONE: &str = "Reevaluate: the input entry is gone";

/// `entry.reevaluate`: appends a new entry and never changes one (ADR 0021 §3). A typed entry
/// is parsed again from its input with the session's current parse context; a command's entry
/// runs the same command again on its source entry's current expression.
fn reevaluate(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(id) = state.highlight else {
        return Vec::new();
    };
    let Some(entry) = state.session.get(id) else {
        return Vec::new();
    };
    let input = entry.input.clone();
    let provenance = entry.provenance.clone();
    match provenance {
        Provenance::Authored => {
            let Some(input) = input else {
                return Vec::new();
            };
            reevaluate_authored(state, registry, &input)
        }
        Provenance::Command {
            command, inputs, ..
        } => reevaluate_command(state, registry, &command, &inputs),
    }
}

/// `entry.reevaluate` of a typed entry: parses its `input` again with the session's current
/// parse context (new definitions apply) and appends the result as typed with the same input,
/// highlighted. A trailing `=` starts a guess job as `author.accept` does; a parse error sets
/// `Reevaluate: <error>`.
fn reevaluate_authored(state: &mut AppState, registry: &Registry, input: &str) -> Vec<Effect> {
    match parse_input(input, &state.session.parse_context()) {
        Ok(Input::Expr(expr)) => {
            let new = state
                .session
                .append(expr, Some(input.to_string()), Provenance::Authored);
            state.highlight = Some(new);
            Vec::new()
        }
        Ok(Input::Guess(expr)) => {
            let Some(spec) = registry.get(run::SIMPLIFY_ID) else {
                return Vec::new();
            };
            run::start_guess(state, spec, expr, input.to_string())
        }
        Err(error) => {
            state.message = Some(format!("Reevaluate: {error}"));
            Vec::new()
        }
    }
}

/// `entry.reevaluate` of a command's entry: runs the command `command` again on its source
/// entry's (`inputs[0]`) current expression, exactly as `Run(command)` would with the source
/// highlighted — an engine command starts a job, a building command appends at once. When the
/// source entry is gone, sets [`REEVALUATE_GONE`].
fn reevaluate_command(
    state: &mut AppState,
    registry: &Registry,
    command: &str,
    inputs: &[EntryId],
) -> Vec<Effect> {
    let Some(source) = inputs.first().copied() else {
        state.message = Some(REEVALUATE_GONE.to_string());
        return Vec::new();
    };
    let Some(expr) = state
        .session
        .get(source)
        .and_then(|entry| entry.expr().cloned())
    else {
        state.message = Some(REEVALUATE_GONE.to_string());
        return Vec::new();
    };
    state.highlight = Some(source);
    let Some(spec) = registry.get(command) else {
        return Vec::new();
    };
    apply_command(state, spec, expr).unwrap_or_default()
}
