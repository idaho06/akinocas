//! `update()`: the app logic (architecture rule 3).

use acas_expr::parser::{Input, parse_input};
use acas_expr::{Expr, ParseError};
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
/// Dispatch:
/// - `EngineDone(job, response)` and `EngineUnavailable(job, reason)` go to
///   [`run::engine_done`] and [`run::engine_unavailable`];
/// - `Run(id)` clears the message, then [`run_id`] applies the command: an unknown id or a
///   failed applicability ([`applicability_refusal`]) only sets a message, a math command runs
///   on the highlighted entry through [`apply_command`], and an App command goes to its helper
///   below (the author line, navigation, delete, undo/redo, re-evaluate).
///
/// Every rule lives on the helper that implements it; see their docs.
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
/// already. An unknown id sets `unknown command <id>`. A math command (anything but an App
/// command) goes through [`apply_command`] first; when that returns `None` — the command is
/// not an engine or building command — the App match below runs (or sets
/// `<Name>: not available yet`).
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
        "nav.prev" => navigate(state, Nav::Prev),
        "nav.next" => navigate(state, Nav::Next),
        "nav.first" => navigate(state, Nav::First),
        "nav.last" => navigate(state, Nav::Last),
        "entry.delete" => delete_highlighted(state),
        "entry.reevaluate" => return reevaluate(state, registry),
        "edit.undo" => undo_redo(state, true),
        "edit.redo" => undo_redo(state, false),
        _ => state.message = Some(format!("{}: not available yet", spec.name)),
    }
    Vec::new()
}

/// The entry `id`'s expression, if the entry exists and has one (a comment has none).
fn entry_expr(state: &AppState, id: EntryId) -> Option<Expr> {
    state
        .session
        .get(id)
        .and_then(|entry| entry.expr().cloned())
}

/// The highlighted entry's expression, if it has one.
fn highlighted_expr(state: &AppState) -> Option<Expr> {
    state.highlight.and_then(|id| entry_expr(state, id))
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
/// does (`Always` commands apply to anything): `<Name>: no entry highlighted` when nothing is
/// highlighted, `<Name>: the entry is a comment` when an expression is needed but the entry is
/// a comment, `<Name>: not a relation` when a relation is needed.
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

/// The author line to accept: its text when it is not blank. A blank line accepts nothing and
/// just returns to Home (the whitespace stays on the line).
fn author_line(state: &mut AppState) -> Option<String> {
    if state.author.trim().is_empty() {
        state.mode = Mode::Home;
        None
    } else {
        Some(state.author.clone())
    }
}

/// Leaves Author mode: clears the author line and returns to Home (after an accepted line, or
/// on `author.cancel`).
fn leave_author(state: &mut AppState) {
    state.author.clear();
    state.mode = Mode::Home;
}

/// What [`append_typed`] did with a line that parsed.
enum Typed {
    /// An ordinary expression: appended as a typed entry (input kept, provenance Authored) and
    /// highlighted; the new entry's id.
    Appended(EntryId),
    /// A trailing `=` (R1): a Simplify guess job was started; the job's effects.
    Guess(Vec<Effect>),
}

impl Typed {
    /// The outcome's effects: the guess job's, none for an appended entry.
    fn into_effects(self) -> Vec<Effect> {
        match self {
            Typed::Appended(_) => Vec::new(),
            Typed::Guess(effects) => effects,
        }
    }
}

/// Parses `text` with the session's parse context and accepts it as a typed entry: an
/// expression is appended (input kept, provenance Authored) and highlighted; a trailing `=`
/// (R1) starts a Simplify guess job (see [`run::start_guess`]). The error is `text`'s parse
/// error when it does not parse.
fn append_typed(
    state: &mut AppState,
    registry: &Registry,
    text: &str,
) -> Result<Typed, ParseError> {
    match parse_input(text, &state.session.parse_context()) {
        Ok(Input::Expr(expr)) => {
            let id = state
                .session
                .append(expr, Some(text.to_string()), Provenance::Authored);
            state.highlight = Some(id);
            Ok(Typed::Appended(id))
        }
        Ok(Input::Guess(expr)) => {
            let effects = match registry.get(run::SIMPLIFY_ID) {
                Some(spec) => run::start_guess(state, spec, expr, text.to_string()),
                None => Vec::new(),
            };
            Ok(Typed::Guess(effects))
        }
        Err(error) => Err(error),
    }
}

/// `author.accept`: accepts the line (see [`author_line`] and [`append_typed`]) — a parsed line
/// is appended or guessed, then cleared and Home; a line that does not parse stays, in Author
/// mode (the author line shows the error).
fn accept_author(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(text) = author_line(state) else {
        return Vec::new();
    };
    match append_typed(state, registry, &text) {
        Ok(typed) => {
            leave_author(state);
            typed.into_effects()
        }
        Err(_) => Vec::new(),
    }
}

/// `author.accept_simplify`: accepts the line as [`accept_author`] does, then simplifies the
/// appended entry as `S` would; a trailing `=`'s guess job is returned as it is.
fn accept_simplify(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(text) = author_line(state) else {
        return Vec::new();
    };
    match append_typed(state, registry, &text) {
        Err(_) => Vec::new(),
        Ok(Typed::Appended(id)) => {
            leave_author(state);
            simplify_entry(state, registry, id)
        }
        Ok(Typed::Guess(effects)) => {
            leave_author(state);
            effects
        }
    }
}

/// `author.cancel`: clears the line and returns to Home (see [`leave_author`]).
fn cancel_author(state: &mut AppState) {
    leave_author(state);
}

/// Simplifies the entry `id` as `S` would: the `algebra.simplify` command applied to its
/// expression (see [`apply_command`]); no entry or no spec, no effects.
fn simplify_entry(state: &mut AppState, registry: &Registry, id: EntryId) -> Vec<Effect> {
    let Some(expr) = entry_expr(state, id) else {
        return Vec::new();
    };
    let Some(spec) = registry.get(run::SIMPLIFY_ID) else {
        return Vec::new();
    };
    apply_command(state, spec, expr).unwrap_or_default()
}

// ---------------------------------------------------------------- navigation

/// A navigation command (`nav.*`).
enum Nav {
    /// `nav.prev`: one entry up.
    Prev,
    /// `nav.next`: one entry down.
    Next,
    /// `nav.first`: the first entry.
    First,
    /// `nav.last`: the last entry.
    Last,
}

impl Nav {
    /// The 1-based position this command moves to, from the current position `current` (the
    /// last entry when nothing is highlighted), clamped to `1..=len`.
    fn target(self, current: usize, len: usize) -> usize {
        match self {
            Nav::Prev => current.saturating_sub(1).max(1),
            Nav::Next => (current + 1).min(len),
            Nav::First => 1,
            Nav::Last => len,
        }
    }
}

/// A navigation command: moves the highlight by 1-based position, clamped to `1..=len`; with no
/// highlight the current position is the last entry; with no entries nothing is highlighted.
fn navigate(state: &mut AppState, nav: Nav) {
    let len = state.session.entries().len();
    if len == 0 {
        state.highlight = None;
        return;
    }
    let current = state.highlighted_position().unwrap_or(len);
    let target = nav.target(current, len);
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

/// `edit.undo`/`edit.redo` (`undo` picks which): undoes or redoes the last change, saying so
/// when there is none (`Nothing to undo` / `Nothing to redo`); a highlight whose entry no
/// longer exists moves to the last entry.
fn undo_redo(state: &mut AppState, undo: bool) {
    let changed = if undo {
        state.session.undo()
    } else {
        state.session.redo()
    };
    if !changed {
        state.message = Some(
            if undo {
                "Nothing to undo"
            } else {
                "Nothing to redo"
            }
            .to_string(),
        );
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
/// is accepted again from its input with the session's current parse context (see
/// [`reevaluate_authored`]); a command's entry runs the same command again on its source
/// entry's current expression (see [`reevaluate_command`]).
fn reevaluate(state: &mut AppState, registry: &Registry) -> Vec<Effect> {
    let Some(id) = state.highlight else {
        return Vec::new();
    };
    let Some(entry) = state.session.get(id) else {
        return Vec::new();
    };
    match &entry.provenance {
        Provenance::Authored => match entry.input.clone() {
            Some(input) => reevaluate_authored(state, registry, &input),
            None => Vec::new(),
        },
        Provenance::Command {
            command, inputs, ..
        } => {
            let command = command.clone();
            let source = inputs.first().copied();
            reevaluate_command(state, registry, &command, source)
        }
    }
}

/// `entry.reevaluate` of a typed entry: accepts its `input` again as a typed entry (see
/// [`append_typed`]) with the session's current parse context (new definitions apply) —
/// appended with the same input and highlighted; a trailing `=` starts a guess job as
/// `author.accept` does. A parse error sets `Reevaluate: <error>`.
fn reevaluate_authored(state: &mut AppState, registry: &Registry, input: &str) -> Vec<Effect> {
    match append_typed(state, registry, input) {
        Ok(typed) => typed.into_effects(),
        Err(error) => {
            state.message = Some(format!("Reevaluate: {error}"));
            Vec::new()
        }
    }
}

/// `entry.reevaluate` of a command's entry: runs the command `command` again on its source
/// entry's (`source`) current expression, exactly as `Run(command)` would with the source
/// highlighted — an engine command starts a job, a building command appends at once. When the
/// source entry is gone or has no expression, sets [`REEVALUATE_GONE`].
fn reevaluate_command(
    state: &mut AppState,
    registry: &Registry,
    command: &str,
    source: Option<EntryId>,
) -> Vec<Effect> {
    let Some((source, expr)) =
        source.and_then(|source| entry_expr(state, source).map(|expr| (source, expr)))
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
