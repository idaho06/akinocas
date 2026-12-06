//! Engine jobs (implementation-plan P5.3b; ADR 0026 §2, §3, §9, as amended by ADR 0027 §2,
//! §12): the requests the engine commands send — decoded from the command's argument
//! defaults, which come from the registry's [`ArgSpec`](crate::spec::ArgSpec)s via
//! [`default_args`](crate::args::default_args) — the pending job that remembers what a result
//! belongs to, and the handling of [`crate::Action::EngineDone`].

use std::collections::BTreeMap;
use std::fmt::Display;

use acas_engine::{
    Branch, EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse, FactorAmount,
    LogMode, SimplifyOptions, TrigMode,
};
use acas_expr::build::eq;
use acas_expr::{Expr, Path};
use acas_session::{ArgValue, EntryId, Provenance};

use crate::args::{default_args, int, text, vars};
use crate::effect::{Effect, JobId};
use crate::env::env_from;
use crate::registry::Registry;
use crate::settings::eval_settings;
use crate::spec::{CommandId, CommandKind, CommandSpec};
use crate::state::AppState;
use crate::update::{DEFAULT_TIME_LIMIT_MS, entry_expr_ref};

/// The id of the Simplify command (`algebra.simplify`): the one command referenced outside its
/// dispatch — `author.accept_simplify` and a trailing `=` run it by name.
pub(crate) const SIMPLIFY_ID: &str = "algebra.simplify";

/// The ids of the engine commands — the ones [`command_op`] decodes into an operation, which
/// therefore start a job when run (ADR 0027 §2: refused while a job runs).
const ENGINE_COMMANDS: &[&str] = &[
    SIMPLIFY_ID,
    "algebra.expand",
    "algebra.factor",
    "algebra.approximate",
    "algebra.solve",
    "algebra.check",
];

/// Whether `id` is an engine command (see [`ENGINE_COMMANDS`]) — one that starts a job when
/// run, and is therefore refused while a job runs (ADR 0027 §2).
pub(crate) fn is_engine_command(id: &str) -> bool {
    ENGINE_COMMANDS.contains(&id)
}

/// The pending job's id, if a job is running (ADR 0027 §2): the job `job.cancel` and
/// `select.exit` cancel.
pub(crate) fn pending_job_id(state: &AppState) -> Option<JobId> {
    state.pending.as_ref().map(|pending| pending.job)
}

/// `job.cancel` (Esc in Home; ADR 0027 §12): cancels the running job — the one
/// [`Effect::CancelEngine`] with the pending job's id. The job stays pending (the app stays
/// busy) until the engine answers. With nothing running: no effects, no message.
pub(crate) fn cancel(state: &AppState) -> Vec<Effect> {
    pending_job_id(state).map_or_else(Vec::new, |job| vec![Effect::CancelEngine(job)])
}

/// An engine job that was started but whose result has not arrived yet. While one is pending
/// the app is busy and a second engine command is refused (ADR 0027 §2, amending ADR 0026 §3),
/// and only the pending job's own [`crate::Action::EngineDone`] is handled.
#[derive(Debug)]
pub(crate) struct Pending {
    /// The job's id.
    job: JobId,
    /// The command that started the job (`algebra.simplify` for a trailing `=` as well).
    command: CommandId,
    /// The entry the command ran on; `None` for a trailing `=` on the author line.
    source: Option<EntryId>,
    /// The selected part of the source the command ran on (`Some(path)`; `None` for the whole
    /// entry, also for a root selection) — the results are recorded with it, a Rewrite result is
    /// put back at it, and an error names the source primed (ADR 0021 §1).
    selection: Option<Path>,
    /// The arguments recorded in the results' provenance (ADR 0026 §9).
    args: BTreeMap<String, ArgValue>,
    /// What the job computes.
    kind: PendingKind,
}

/// What a job runs on and records (ADR 0026 §9): the source entry, the selected part of it the
/// command ran on, and the arguments — the [`Pending`] fields without the job id, command and
/// kind. Travels through [`run_op`], [`start`] and [`start_job`] together.
#[derive(Debug)]
pub(crate) struct JobTarget {
    /// The entry the command ran on; `None` for a trailing `=` on the author line.
    pub(crate) source: Option<EntryId>,
    /// The selected part of the source the command ran on (`Some(path)`; `None` for the whole
    /// entry, also for a root selection).
    pub(crate) selection: Option<Path>,
    /// The arguments recorded in the results' provenance (ADR 0026 §9).
    pub(crate) args: BTreeMap<String, ArgValue>,
}

/// What a pending job computes.
#[derive(Debug)]
enum PendingKind {
    /// An engine command on an entry: each result becomes a `Command` entry; a Rewrite
    /// command's results are put back at the selection (see [`put_back`]).
    Command {
        /// Whether the command is a Rewrite command.
        rewrite: bool,
    },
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

/// Runs the engine command `spec`: starts the job for `op` on what `target` says — the
/// highlighted entry and the selected part the command ran on, recording its arguments (ADR
/// 0026 §9) — and returns the one [`Effect::RunEngine`]. When the session's settings do not
/// evaluate, sets `<Name>(#n): <error>` and returns no effects.
pub(crate) fn run_op(
    state: &mut AppState,
    spec: &CommandSpec,
    op: EngineOp,
    target: JobTarget,
) -> Vec<Effect> {
    start(
        state,
        spec,
        target,
        op,
        PendingKind::Command {
            rewrite: spec.kind == CommandKind::Rewrite,
        },
    )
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
    start(
        state,
        spec,
        JobTarget {
            source: None,
            selection: None,
            args,
        },
        op,
        kind,
    )
}

/// `EngineDone(job, response)`: handles the result of the pending job `job`; any other job
/// changes nothing, and a job is handled only once (its pending entry is taken out). A
/// `Err(EngineError::Cancelled)` answer says `aborted` (derive-reference check 24; ADR 0027
/// §2). Always returns no effects.
pub(crate) fn engine_done(
    state: &mut AppState,
    registry: &Registry,
    job: JobId,
    response: EngineResponse,
) -> Vec<Effect> {
    let Some(pending) = take_pending(state, job) else {
        return Vec::new();
    };
    // The answer replaces whatever the status line said while the job ran (the busy refusal).
    state.message = None;
    match response {
        Ok(output) if output.results.is_empty() && output.note.is_none() => {
            fail(state, registry, &pending, "the engine gave no result");
        }
        Ok(output) => finish_ok(state, pending, output),
        Err(error) => {
            if matches!(error, EngineError::Cancelled) {
                fail(state, registry, &pending, "aborted");
            } else {
                fail(state, registry, &pending, &error);
            }
        }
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
    state.message = Some(error_message(
        state,
        name,
        pending.source,
        pending.selection.as_ref(),
        error,
    ));
}

// ---------------------------------------------------------------- requests

/// Builds the request for `op` and starts the job `kind` for the command `spec` on what `target`
/// says — the source entry, the selected part and the arguments to record (ADR 0026 §9):
/// returns the one [`Effect::RunEngine`]. When the session's settings do not evaluate, sets
/// `<Name>(#n): <error>` (see [`error_message`]) and returns no effects.
fn start(
    state: &mut AppState,
    spec: &CommandSpec,
    target: JobTarget,
    op: EngineOp,
    kind: PendingKind,
) -> Vec<Effect> {
    match request(state, op) {
        Ok(request) => start_job(state, &spec.id, target, kind, request),
        Err(error) => {
            state.message = Some(error_message(
                state,
                &spec.name,
                target.source,
                target.selection.as_ref(),
                &error,
            ));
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

/// Starts a job: takes the next job id, increments it, records the pending job and returns the
/// one [`Effect::RunEngine`]. A second job is never started while one is pending (ADR 0027
/// §2): the callers refuse an engine command while the app is busy.
fn start_job(
    state: &mut AppState,
    command: &CommandId,
    target: JobTarget,
    kind: PendingKind,
    request: EngineRequest,
) -> Vec<Effect> {
    let job = JobId(state.next_job);
    state.next_job += 1;
    state.pending = Some(Pending {
        job,
        command: command.clone(),
        source: target.source,
        selection: target.selection,
        args: target.args,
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
/// trailing `=`, appends `expr = result` as typed — and sends a note to the message. A Rewrite
/// command that ran on a selected part puts each result back into the source entry at the
/// selection (see [`put_back`]); every result is recorded with the job's selection.
fn finish_ok(state: &mut AppState, pending: Pending, output: EngineOutput) {
    match pending.kind {
        PendingKind::Command { rewrite } => {
            for result in output.results {
                let expr = put_back(state, &pending, rewrite, result);
                state.append_command(
                    expr,
                    &pending.command,
                    pending.source.iter().copied().collect(),
                    pending.args.clone(),
                    pending.selection.clone(),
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

/// Puts the result `result` of the pending job back into the source entry's current expression
/// at the job's selection: a Rewrite command replaces only the selected part of a copy of the
/// whole entry, kept nested (ADR 0021 §1). A Build command's result — or a result whose source
/// entry or part is gone — is the result itself.
fn put_back(state: &AppState, pending: &Pending, rewrite: bool, result: Expr) -> Expr {
    if let Some(path) = &pending.selection
        && rewrite
        && let Some(source) = pending.source.and_then(|id| entry_expr_ref(state, id))
        && let Ok(whole) = source.replace_at(path, result.clone())
    {
        whole
    } else {
        result
    }
}

/// The message when the command `name` run on `source` fails: `<Name>(#n): <error>` with the
/// source's current position — primed `<Name>(#n'): <error>` when it ran on a selected part
/// (`selection`) — `<Name>(#?): <error>` when the source is gone, and `<Name>: <error>` when
/// the job had no source (a trailing `=`).
pub(crate) fn error_message(
    state: &AppState,
    name: &str,
    source: Option<EntryId>,
    selection: Option<&Path>,
    error: &(impl Display + ?Sized),
) -> String {
    let Some(source) = source else {
        return format!("{name}: {error}");
    };
    let mut label = state.session.position_label(source);
    if selection.is_some() {
        label.push('\'');
    }
    format!("{name}({label}): {error}")
}
