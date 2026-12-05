//! Engine jobs (implementation-plan P5.3b; ADR 0026 §2, §3, §9): the requests the engine
//! commands send, the pending job that remembers what a result belongs to, and the handling of
//! [`crate::Action::EngineDone`].

use std::collections::BTreeMap;
use std::fmt::Display;

use acas_engine::{
    EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse, FactorAmount,
    SimplifyOptions,
};
use acas_expr::build::eq;
use acas_expr::{Expr, Head, Name};
use acas_session::{ArgValue, EntryId, Provenance};

use crate::defaults::preferred_variable;
use crate::effect::{Effect, JobId};
use crate::env::env_from;
use crate::registry::Registry;
use crate::settings::eval_settings;
use crate::spec::CommandSpec;
use crate::state::{AppState, args_map};
use crate::update::DEFAULT_TIME_LIMIT_MS;

/// An engine job that was started but whose result has not arrived yet. Starting a job replaces
/// the pending one, and only the pending job's own [`crate::Action::EngineDone`] is handled
/// (ADR 0026 §3).
#[derive(Debug)]
pub(crate) struct Pending {
    /// The job's id.
    job: JobId,
    /// The command that started the job (`algebra.simplify` for a trailing `=` as well).
    command: String,
    /// The entry the command ran on; `None` for a trailing `=` on the author line.
    source: Option<EntryId>,
    /// The arguments recorded in the results' provenance (ADR 0026 §9).
    args: BTreeMap<String, ArgValue>,
    /// What the job computes.
    kind: PendingKind,
}

/// What a pending job computes.
#[derive(Debug)]
enum PendingKind {
    /// An engine command on an entry: each result becomes a `Command` entry.
    Command,
    /// `expr =` on the author line (R1): when done, `expr = result` is appended as typed.
    Guess {
        /// The expression before the `=`.
        expr: Expr,
        /// The whole author line, kept as the entry's input.
        input: String,
    },
}

/// Whether `id` is one of the engine commands (P5.3b).
pub(crate) fn is_engine_command(id: &str) -> bool {
    matches!(
        id,
        "algebra.simplify"
            | "algebra.expand"
            | "algebra.factor"
            | "algebra.approximate"
            | "algebra.solve"
            | "algebra.check"
    )
}

/// Runs the engine command `spec` on the highlighted entry's expression `expr`: builds its
/// request and starts a job, returning the one [`Effect::RunEngine`]. When the session's
/// settings do not evaluate, sets `<Name>(#n): <error>` and returns no effects.
pub(crate) fn run_command(state: &mut AppState, spec: &CommandSpec, expr: &Expr) -> Vec<Effect> {
    let Some((op, args)) = command_op(spec.id.as_str(), expr) else {
        return Vec::new();
    };
    let source = state.highlight;
    match request(state, op) {
        Ok(request) => start_job(
            state,
            spec.id.as_str(),
            source,
            args,
            PendingKind::Command,
            request,
        ),
        Err(error) => {
            state.message = Some(error_message(state, &spec.name, source, &error));
            Vec::new()
        }
    }
}

/// `author.accept` of a trailing `=` (R1): starts a Simplify job of `expr`; when it is done,
/// `expr = result` is appended as typed. The line is cleared and the mode is Home already.
pub(crate) fn start_guess(
    state: &mut AppState,
    registry: &Registry,
    expr: Expr,
    input: String,
) -> Vec<Effect> {
    let op = EngineOp::Simplify {
        expr: expr.clone(),
        options: SimplifyOptions::default(),
    };
    match request(state, op) {
        Ok(request) => start_job(
            state,
            "algebra.simplify",
            None,
            simplify_args(),
            PendingKind::Guess { expr, input },
            request,
        ),
        Err(error) => {
            let name = registry.display_name("algebra.simplify");
            state.message = Some(error_message(state, name, None, &error));
            Vec::new()
        }
    }
}

/// `EngineDone(job, response)`: handles the result of the pending job `job`; any other job
/// changes nothing, and a job is handled only once (its pending entry is taken out). Always
/// returns no effects.
pub(crate) fn engine_done(
    state: &mut AppState,
    registry: &Registry,
    job: JobId,
    response: EngineResponse,
) -> Vec<Effect> {
    let Some(pending) = take_pending(state, job) else {
        return Vec::new();
    };
    match response {
        Ok(output) if output.results.is_empty() && output.note.is_none() => {
            fail(state, registry, &pending, "the engine gave no result");
        }
        Ok(output) => finish_ok(state, pending, output),
        Err(error) => fail(state, registry, &pending, &error),
    }
    Vec::new()
}

/// `EngineUnavailable(job, reason)`: the pending job `job` could not run because there is no
/// engine; sets `<Name>(#n): engine not available: <reason>`. Any other job changes nothing.
pub(crate) fn engine_unavailable(
    state: &mut AppState,
    registry: &Registry,
    job: JobId,
    reason: &str,
) -> Vec<Effect> {
    if let Some(pending) = take_pending(state, job) {
        let error = format!("engine not available: {reason}");
        fail(state, registry, &pending, &error);
    }
    Vec::new()
}

/// Takes the pending job out of `state` if it is `job`; otherwise leaves it and gives `None`.
fn take_pending(state: &mut AppState, job: JobId) -> Option<Pending> {
    if state.pending.as_ref()?.job == job {
        state.pending.take()
    } else {
        None
    }
}

/// Sets the message for the pending job's failure: `<Name>(#n): <error>` (see
/// [`error_message`]).
fn fail(
    state: &mut AppState,
    registry: &Registry,
    pending: &Pending,
    error: &(impl Display + ?Sized),
) {
    let name = registry.display_name(&pending.command);
    state.message = Some(error_message(state, name, pending.source, error));
}

// ---------------------------------------------------------------- requests

/// The engine operation and the recorded arguments (ADR 0026 §9) of the command `id` on `expr`,
/// with the form defaults (ADR 0026 §2); `None` when `id` is not an engine command.
fn command_op(id: &str, expr: &Expr) -> Option<(EngineOp, BTreeMap<String, ArgValue>)> {
    let (op, args) = match id {
        "algebra.simplify" => (
            EngineOp::Simplify {
                expr: expr.clone(),
                options: SimplifyOptions::default(),
            },
            simplify_args(),
        ),
        "algebra.expand" => (
            EngineOp::Expand {
                expr: expr.clone(),
                vars: Vec::new(),
            },
            vars_arg(&[]),
        ),
        "algebra.factor" => (
            EngineOp::Factor {
                expr: expr.clone(),
                amount: FactorAmount::Rational,
                vars: Vec::new(),
            },
            factor_args(),
        ),
        "algebra.approximate" => (
            EngineOp::Approximate {
                expr: expr.clone(),
                digits: 6,
            },
            digits_args(),
        ),
        "algebra.solve" => {
            let vars = solve_vars(expr);
            (
                EngineOp::Solve {
                    expr: expr.clone(),
                    vars: vars.clone(),
                },
                vars_arg(&vars),
            )
        }
        "algebra.check" => (EngineOp::Check(expr.clone()), BTreeMap::new()),
        _ => return None,
    };
    Some((op, args))
}

/// Solve's variables (derive-reference §2c check 14): a top-level vector (a system) is solved
/// for all its variables; anything else for [`preferred_variable`], or all when it has none.
fn solve_vars(expr: &Expr) -> Vec<Name> {
    if matches!(expr, Expr::Node(Head::Vector, _)) {
        return Vec::new();
    }
    preferred_variable(expr).into_iter().collect()
}

/// The engine request for `op`: the session's definitions and settings and the default time
/// limit. An assumption that does not parse is an error.
fn request(state: &AppState, op: EngineOp) -> Result<EngineRequest, EngineError> {
    Ok(EngineRequest {
        op,
        env: env_from(state.session.definitions()),
        settings: eval_settings(state.session.settings())?,
        time_limit_ms: DEFAULT_TIME_LIMIT_MS,
    })
}

/// Starts a job: takes the next job id, increments it, replaces the pending job and returns the
/// one [`Effect::RunEngine`] (ADR 0026 §3).
fn start_job(
    state: &mut AppState,
    command: &str,
    source: Option<EntryId>,
    args: BTreeMap<String, ArgValue>,
    kind: PendingKind,
    request: EngineRequest,
) -> Vec<Effect> {
    let job = JobId(state.next_job);
    state.next_job += 1;
    state.pending = Some(Pending {
        job,
        command: command.to_string(),
        source,
        args,
        kind,
    });
    vec![Effect::RunEngine(job, request)]
}

// ---------------------------------------------------------------- recorded arguments

/// Simplify's recorded arguments: the choices as their labels (ADR 0026 §9).
fn simplify_args() -> BTreeMap<String, ArgValue> {
    args_map(&[
        ("trig", ArgValue::Text("Auto".to_string())),
        ("log", ArgValue::Text("Auto".to_string())),
        ("branch", ArgValue::Text("Principal".to_string())),
    ])
}

/// Factor's recorded arguments: the amount as its label, all variables.
fn factor_args() -> BTreeMap<String, ArgValue> {
    args_map(&[
        ("vars", ArgValue::Text(String::new())),
        ("amount", ArgValue::Text("Rational".to_string())),
    ])
}

/// Approximate's recorded argument: the digits as an `Int` (ADR 0026 §9).
fn digits_args() -> BTreeMap<String, ArgValue> {
    args_map(&[("digits", ArgValue::Int(6))])
}

/// A `vars` argument: the names joined by `,` (empty for all, ADR 0026 §9).
fn vars_arg(vars: &[Name]) -> BTreeMap<String, ArgValue> {
    let names = vars
        .iter()
        .map(|name| name.as_str())
        .collect::<Vec<_>>()
        .join(",");
    args_map(&[("vars", ArgValue::Text(names))])
}

// ---------------------------------------------------------------- results

/// The pending job succeeded: appends its results and highlights the last one — or, for a
/// trailing `=`, appends `expr = result` as typed — and sends a note to the message.
fn finish_ok(state: &mut AppState, pending: Pending, output: EngineOutput) {
    match pending.kind {
        PendingKind::Command => {
            for result in output.results {
                state.append_command(
                    result,
                    &pending.command,
                    pending.source.iter().copied().collect(),
                    pending.args.clone(),
                );
            }
        }
        PendingKind::Guess { expr, input } => {
            if let Some(result) = output.results.into_iter().next() {
                let id = state
                    .session
                    .append(eq(expr, result), Some(input), Provenance::Authored);
                state.highlight = Some(id);
            }
        }
    }
    if let Some(note) = output.note {
        state.message = Some(note);
    }
}

/// The message for an engine error of the command `name` on `source`: `<Name>(#n): <error>`
/// with the source's current position, `<Name>(#?): <error>` when the source is gone, and
/// `<Name>: <error>` when the job had no source (a trailing `=`).
fn error_message(
    state: &AppState,
    name: &str,
    source: Option<EntryId>,
    error: &(impl Display + ?Sized),
) -> String {
    let Some(source) = source else {
        return format!("{name}: {error}");
    };
    let position = state
        .session
        .position_of(source)
        .map_or_else(|| "#?".to_string(), |n| format!("#{n}"));
    format!("{name}({position}): {error}")
}
