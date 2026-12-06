//! Engine jobs (implementation-plan P5.3b; ADR 0026 §2, §3, §9): the requests the engine
//! commands send — decoded from the command's argument defaults, which come from the registry's
//! [`ArgSpec`](crate::spec::ArgSpec)s via [`default_args`](crate::args::default_args) — the
//! pending job that remembers what a result belongs to, and the handling of
//! [`crate::Action::EngineDone`].

use std::collections::BTreeMap;
use std::fmt::Display;

use acas_engine::{
    Branch, EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse, FactorAmount,
    LogMode, SimplifyOptions, TrigMode,
};
use acas_expr::Expr;
use acas_expr::build::eq;
use acas_session::{ArgValue, EntryId, Provenance};

use crate::args::{default_args, int, text, vars};
use crate::effect::{Effect, JobId};
use crate::env::env_from;
use crate::registry::Registry;
use crate::settings::eval_settings;
use crate::spec::{CommandId, CommandSpec};
use crate::state::AppState;
use crate::update::DEFAULT_TIME_LIMIT_MS;

/// The id of the Simplify command (`algebra.simplify`): the one command referenced outside its
/// dispatch — `author.accept_simplify` and a trailing `=` run it by name.
pub(crate) const SIMPLIFY_ID: &str = "algebra.simplify";

/// An engine job that was started but whose result has not arrived yet. Starting a job replaces
/// the pending one, and only the pending job's own [`crate::Action::EngineDone`] is handled
/// (ADR 0026 §3).
#[derive(Debug)]
pub(crate) struct Pending {
    /// The job's id.
    job: JobId,
    /// The command that started the job (`algebra.simplify` for a trailing `=` as well).
    command: CommandId,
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

/// Decodes the engine command `id` into its operation on the target expression — taken out of
/// `expr` by value — from the arguments `args` (the command's defaults, from
/// [`default_args`](crate::args::default_args)); `None` when `id` is not an engine command, in
/// which case `expr` is left in place for the building commands.
pub(crate) fn command_op(
    id: &str,
    expr: &mut Option<Expr>,
    args: &BTreeMap<String, ArgValue>,
) -> Option<EngineOp> {
    let op = match id {
        SIMPLIFY_ID => EngineOp::Simplify {
            expr: expr.take()?,
            options: simplify_options(args),
        },
        "algebra.expand" => EngineOp::Expand {
            expr: expr.take()?,
            vars: vars(args, "vars"),
        },
        "algebra.factor" => EngineOp::Factor {
            expr: expr.take()?,
            amount: factor_amount(text(args, "amount")),
            vars: vars(args, "vars"),
        },
        "algebra.approximate" => EngineOp::Approximate {
            expr: expr.take()?,
            digits: digits(args)?,
        },
        "algebra.solve" => EngineOp::Solve {
            expr: expr.take()?,
            vars: vars(args, "vars"),
        },
        "algebra.check" => EngineOp::Check(expr.take()?),
        _ => return None,
    };
    Some(op)
}

/// Runs the engine command `spec`: starts the job for `op` on the highlighted entry, recording
/// `args` (ADR 0026 §9), and returns the one [`Effect::RunEngine`]. When the session's settings
/// do not evaluate, sets `<Name>(#n): <error>` and returns no effects.
pub(crate) fn run_op(
    state: &mut AppState,
    spec: &CommandSpec,
    op: EngineOp,
    args: BTreeMap<String, ArgValue>,
) -> Vec<Effect> {
    let source = state.highlight;
    start(state, spec, source, op, args, PendingKind::Command)
}

/// `author.accept` of a trailing `=` (R1): starts a Simplify job of `expr`, built from the
/// `algebra.simplify` spec `spec` exactly as [`command_op`] does; when it is done, `expr = result`
/// is appended as typed. The line is cleared and the mode is Home already.
pub(crate) fn start_guess(
    state: &mut AppState,
    spec: &CommandSpec,
    expr: Expr,
    input: String,
) -> Vec<Effect> {
    let args = default_args(spec, &expr);
    let mut target = Some(expr);
    let Some(op) = command_op(spec.id.as_str(), &mut target, &args) else {
        return Vec::new();
    };
    let kind = PendingKind::Guess {
        expr: op.expr().clone(),
        input,
    };
    start(state, spec, None, op, args, kind)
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
    let name = registry.display_name(pending.command.as_str());
    state.message = Some(error_message(state, name, pending.source, error));
}

// ---------------------------------------------------------------- requests

/// Builds the request for `op` and starts the job `kind` for the command `spec` on `source`,
/// recording `args` (ADR 0026 §9): returns the one [`Effect::RunEngine`]. When the session's
/// settings do not evaluate, sets `<Name>(#n): <error>` (see [`error_message`]) and returns no
/// effects.
fn start(
    state: &mut AppState,
    spec: &CommandSpec,
    source: Option<EntryId>,
    op: EngineOp,
    args: BTreeMap<String, ArgValue>,
    kind: PendingKind,
) -> Vec<Effect> {
    match request(state, op) {
        Ok(request) => start_job(state, &spec.id, source, args, kind, request),
        Err(error) => {
            state.message = Some(error_message(state, &spec.name, source, &error));
            Vec::new()
        }
    }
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
    command: &CommandId,
    source: Option<EntryId>,
    args: BTreeMap<String, ArgValue>,
    kind: PendingKind,
    request: EngineRequest,
) -> Vec<Effect> {
    let job = JobId(state.next_job);
    state.next_job += 1;
    state.pending = Some(Pending {
        job,
        command: command.clone(),
        source,
        args,
        kind,
    });
    vec![Effect::RunEngine(job, request)]
}

// ---------------------------------------------------------------- decoding the arguments

/// Simplify's options from the recorded choice labels (ADR 0019, ADR 0024 §7): Auto/Collect/
/// Expand for Trigonometry and Logarithm, Principal/Real/Any for Branch; any other label is the
/// default (Auto, Auto, Principal).
fn simplify_options(args: &BTreeMap<String, ArgValue>) -> SimplifyOptions {
    SimplifyOptions {
        trig: trig_mode(text(args, "trig")),
        log: log_mode(text(args, "log")),
        branch: branch(text(args, "branch")),
    }
}

/// The Trigonometry label as a [`TrigMode`]; Auto (or anything else) is the default.
fn trig_mode(label: Option<&str>) -> TrigMode {
    match label {
        Some("Collect") => TrigMode::Collect,
        Some("Expand") => TrigMode::Expand,
        _ => TrigMode::Auto,
    }
}

/// The Logarithm label as a [`LogMode`]; Auto (or anything else) is the default.
fn log_mode(label: Option<&str>) -> LogMode {
    match label {
        Some("Collect") => LogMode::Collect,
        Some("Expand") => LogMode::Expand,
        _ => LogMode::Auto,
    }
}

/// The Branch label as a [`Branch`]; Principal (or anything else) is the default.
fn branch(label: Option<&str>) -> Branch {
    match label {
        Some("Real") => Branch::Real,
        Some("Any") => Branch::Any,
        _ => Branch::Principal,
    }
}

/// Factor's amount label as a [`FactorAmount`]; Rational (or anything else) is the default.
fn factor_amount(label: Option<&str>) -> FactorAmount {
    match label {
        Some("Trivial") => FactorAmount::Trivial,
        Some("Squarefree") => FactorAmount::Squarefree,
        Some("raDical") => FactorAmount::Radical,
        Some("Complex") => FactorAmount::Complex,
        _ => FactorAmount::Rational,
    }
}

/// The `digits` argument as a `u32`; `None` when it is missing or negative.
fn digits(args: &BTreeMap<String, ArgValue>) -> Option<u32> {
    u32::try_from(int(args, "digits")?).ok()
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
    format!("{name}({}): {error}", state.session.position_label(source))
}
