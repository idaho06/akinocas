//! Engine jobs: the requests the engine commands send — decoded from the submitted
//! form's argument values, or from the command's argument defaults (which come from the registry's
//! [`ArgSpec`](crate::spec::ArgSpec)s via [`default_args`](crate::args::default_args)) for the
//! runs without a form — the pending job that remembers what a result belongs to, the
//! "run and simplify" chain of Ctrl+Enter, the
//! Simplify job of `plot.add`, and the handling of
//! [`crate::Action::EngineDone`].

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Display;
use std::sync::mpsc::Sender;

use acas_engine::{
    Branch, EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse, Env, EvalOrder,
    FactorAmount, LogMode, SimplifyOptions, Text, TrigMode,
};
use acas_expr::build::eq;
use acas_expr::radix::working_digits;
use acas_expr::{Expr, Name, NumberStyle, ParseErrorKind, Path};
use acas_session::{ArgValue, EntryId, Session, SessionSettings};

use crate::args::{default_args, expr as arg_expr, int, text, vars};
use crate::display::display_style;
use crate::effect::{Effect, JobId};
use crate::env::env_from;
use crate::localize;
use crate::mcp::{McpReply, entry_line, send, with_warning};
use crate::plot;
use crate::registry::Registry;
use crate::settings::{MCP_DEFAULT_DIGITS, eval_settings};
use crate::spec::{CommandId, CommandKind, CommandSpec};
use crate::state::AppState;
use crate::status::{Message, MessageKind};
use crate::update::{BUSY_MESSAGE, append_authored, entry_expr_ref};

/// The id of the Simplify command (`algebra.simplify`): the one command referenced outside its
/// dispatch — `author.accept_simplify` and a trailing `=` run it by name.
pub(crate) const SIMPLIFY_ID: &str = "algebra.simplify";

/// Whether the arguments `args` ask for "run and simplify": the
/// argument `then` holds the Simplify command's id as text — the same value
/// [`acas_session::Session::origin_text`] wraps the origin in — so a re-evaluate that replays
/// the recorded arguments gets it for free. Any other `then` value is ignored.
pub(crate) fn wants_simplify(args: &BTreeMap<String, ArgValue>) -> bool {
    matches!(args.get("then"), Some(ArgValue::Text(id)) if id == SIMPLIFY_ID)
}

/// The ids of the engine commands — exactly the ids [`command_op`] decodes into an operation,
/// which therefore starts a job when run; while a job runs such a command's form still opens,
/// and its submit is refused.
const ENGINE_COMMANDS: &[&str] = &[
    SIMPLIFY_ID,
    "algebra.expand",
    "algebra.factor",
    "algebra.approximate",
    "algebra.solve",
    "algebra.solve_general",
    "algebra.check",
];

/// Whether `id` is an engine command — one of [`ENGINE_COMMANDS`], the ids [`command_op`]
/// decodes.
pub(crate) fn is_engine_command(id: &str) -> bool {
    ENGINE_COMMANDS.contains(&id)
}

/// `job.cancel` (Esc in Home) and `select.exit` while busy: cancels the running
/// job — the one [`Effect::CancelEngine`] with the pending job's id. The job stays pending (the
/// app stays busy) until the engine answers. With nothing running: no effects, no message.
pub(crate) fn cancel(state: &AppState) -> Vec<Effect> {
    state
        .pending
        .as_ref()
        .map_or_else(Vec::new, |pending| vec![Effect::CancelEngine(pending.job)])
}

/// The MCP `cancel_run` request: cancels the pending job — the one [`Effect::CancelEngine`],
/// exactly as [`cancel`] — but only when an MCP request started it (the pending job's
/// `mcp` is `Some`); a job the window started is left alone. With nothing pending: no
/// effects.
pub(crate) fn cancel_mcp(state: &AppState) -> Vec<Effect> {
    match state.pending.as_ref() {
        Some(pending) if pending.mcp.is_some() => cancel(state),
        _ => Vec::new(),
    }
}

/// What an MCP request waiting on a job needs when the job answers: its reply channel,
/// whether the run is transient (no result lands as an entry, see [`engine_done`]), the
/// number style the reply's results are written in (see [`reply_style`]), and the parse
/// warning of the request's expression arguments — diagnosed before the job started, since
/// the answer comes later, when appends may have changed the parse context. The warning rides
/// to the reply: merged into an engine reply's warning ahead of the engine's own, or the last
/// `warning:` line of a trailing-`=` append's replied line (see [`send_done_reply`]).
#[derive(Clone, Debug)]
pub(crate) struct McpReplyPlan {
    /// The MCP reply channel: the engine's answer goes to it in [`engine_done`], success or
    /// failure.
    pub(crate) reply: Sender<McpReply>,
    /// Whether the run is transient: the answer is replied as usual, but no result lands as
    /// an entry.
    pub(crate) transient: bool,
    /// The number style of the run's reply.
    pub(crate) style: NumberStyle,
    /// The parse warning of the request's expression arguments, joined by `; `; `None` when
    /// there are none.
    pub(crate) parse_warning: Option<String>,
}

/// An engine job that was started but whose result has not arrived yet. While one is pending
/// the app is busy and a second engine command is refused,
/// and only the pending job's own [`crate::Action::EngineDone`] is handled.
#[derive(Debug)]
pub(crate) struct Pending {
    /// The job's id.
    job: JobId,
    /// The command that started the job (`algebra.simplify` for a trailing `=` as well).
    command: CommandId,
    /// What the job runs on and records: the source entry, the selected part of
    /// it the command ran on, and the arguments — see [`JobTarget`].
    target: JobTarget,
    /// What the job computes.
    kind: PendingKind,
    /// The MCP request waiting on the job, when an MCP request started it — the engine's
    /// answer goes to its channel in [`engine_done`], success or failure — an engine reply for
    /// a run request, the new entry's `#n` line for a trailing-`=` append, with the first
    /// appended result entry's 1-based position when the results landed. `None` for jobs the
    /// UI started.
    pub(crate) mcp: Option<McpReplyPlan>,
}

/// The definitions and assumptions a command acts with: the engine environment of the
/// definitions above its source entry and the assumptions of the declarations above it — the
/// whole session's for no source entry. Built once where the command starts and carried on
/// its [`JobTarget`], so every job a "run and simplify" chain starts reads what the command
/// started with, however the session changes while the first job runs.
#[derive(Clone, Debug)]
pub(crate) struct Scope {
    /// The engine environment of the definitions in force.
    pub(crate) env: Env,
    /// The assumptions of the declarations in force, in the session settings' spelling.
    pub(crate) assumptions: Vec<String>,
}

impl Scope {
    /// The scope of a command on the source entry `source`: what [`Session::definitions_for`]
    /// and [`Session::assumptions_for`] read for it.
    pub(crate) fn of(session: &Session, source: Option<EntryId>) -> Scope {
        Scope {
            env: env_from(&session.definitions_for(source)),
            assumptions: session.assumptions_for(source),
        }
    }
}

/// What a job runs on and records: the source entry, the selected part of it the
/// command ran on, the arguments, the session settings, the `#n` entry references of an
/// MCP run's input text, the scope the command started with, and the parse warning of the
/// author line that started the job. Travels through [`run_op`], [`start`] and [`start_job`]
/// together, and is kept on the pending job as its `target`.
#[derive(Debug)]
pub(crate) struct JobTarget {
    /// The entry the command ran on; `None` for a trailing `=` on the author line, or a typed
    /// expression in a form's expression field.
    pub(crate) source: Option<EntryId>,
    /// The selected part of the source the command ran on (`Some(path)`; `None` for the whole
    /// entry, also for a root selection).
    pub(crate) selection: Option<Path>,
    /// The arguments recorded in the results' provenance.
    pub(crate) args: BTreeMap<String, ArgValue>,
    /// The `#n` entry references of an MCP run's input text, recorded in the results' provenance
    /// inputs; empty for jobs the UI started.
    pub(crate) refs: Vec<EntryId>,
    /// The session settings the command ran with, recorded in the results' provenance.
    pub(crate) settings: SessionSettings,
    /// The definitions and assumptions the command started with; the jobs a chain starts keep
    /// them (see [`Scope`]).
    pub(crate) scope: Scope,
    /// The parse warning of the author line whose accept started the job, joined by `; ` —
    /// computed before the line was appended, which changes the parse context. Shown ahead of
    /// the engine's own message when the job answers, so the answer does not lose it; `None`
    /// for jobs no author accept started.
    pub(crate) parse_warning: Option<String>,
}

/// What a pending job computes.
#[derive(Debug)]
enum PendingKind {
    /// An engine command on an entry: each result becomes a `Command` entry; a Rewrite
    /// command's results are put back at the selection (see [`put_back`]).
    Command {
        /// Whether the command is a Rewrite command.
        rewrite: bool,
        /// What "run and simplify" does with the results: the
        /// chain of Simplify jobs, if any.
        then: Then,
    },
    /// `expr =` on the author line: when done, `expr = result` is appended as typed.
    Guess {
        /// The expression before the `=`.
        expr: Expr,
        /// The whole author line, kept as the entry's input.
        input: String,
    },
    /// A `plot.add` through the engine: the Simplify job on the expanded
    /// target; when it answers, its first result is plotted as the source entry's curve (see
    /// [`plot::add_simplified`]) — nothing is appended to the entries. The source entry travels
    /// on the job's `target`.
    Plot,
}

/// The "run and simplify" chain of a Ctrl+Enter run, carried on a pending command job: the
/// command's own job runs first, then a Simplify job
/// (default options) on each raw result, one at a time, all within the same busy period.
#[derive(Debug)]
enum Then {
    /// A plain run: the job's results are appended as it answers.
    None,
    /// Ctrl+Enter on an engine command: the pending job is the command's own job; when it
    /// answers successfully, its raw results (the parts only, before any put back) are
    /// simplified one at a time — a Simplify job starts on the first, and so on (see
    /// [`Then::Simplifying`]).
    Own,
    /// A Simplify job of the chain is pending: it runs on one raw result of the command's own
    /// job; when it answers, its first result is put back (a Rewrite on a part, as [`put_back`]
    /// does) and appended, then the next raw result is simplified, or the chain ends.
    Simplifying {
        /// The raw results still to simplify after the one the pending job runs on.
        rest: VecDeque<Expr>,
        /// The message the chain carries to its end: the first job's note, or the first warning
        /// of the chain — a warning wins over the note.
        message: Option<Message>,
    },
}

/// Decodes the engine command `id` into its operation on the target expression — taken out of
/// `expr` by value — from the arguments `args` (a submitted form's values, or the command's
/// defaults, from [`default_args`](crate::args::default_args)); `None` when `id` is not an
/// engine command or an argument is missing, in which case `expr` is left in place. The arms
/// are exactly the ids of [`ENGINE_COMMANDS`].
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
        "algebra.approximate" => {
            let digits = digits(args)?;
            EngineOp::Approximate {
                expr: expr.take()?,
                digits,
            }
        }
        "algebra.solve" => EngineOp::Solve {
            expr: expr.take()?,
            vars: vars(args, "vars"),
        },
        "algebra.solve_general" => {
            let var = text(args, "var").filter(|v| !v.is_empty()).map(Name::new);
            let interval = arg_expr(args, "lower")
                .zip(arg_expr(args, "upper"))
                .map(|(lower, upper)| (lower.clone(), upper.clone()));
            EngineOp::SolveGeneral {
                expr: expr.take()?,
                var,
                interval,
            }
        }
        "algebra.check" => EngineOp::Check(expr.take()?),
        _ => return None,
    };
    Some(op)
}

/// The Simplify operation on `expr` with the default options (Auto, Auto, Principal) — the
/// same operation [`command_op`] builds for [`SIMPLIFY_ID`] with empty arguments.
pub(crate) fn simplify_op(expr: Expr) -> EngineOp {
    EngineOp::Simplify {
        expr,
        options: SimplifyOptions::default(),
    }
}

/// Runs the engine command `spec`: starts the job for `op` on what `target` says — the
/// highlighted entry and the selected part the command ran on, recording its arguments — and
/// returns the one [`Effect::RunEngine`]. With `then` ("run and simplify", Ctrl+Enter), the
/// job is marked [`Then::Own`]: when it answers successfully,
/// its results are not appended yet; a Simplify job (default options, [`simplify_op`]) starts
/// on each raw result in turn (see [`simplify_next`]). When the session's settings do not
/// evaluate, sets `<Name>(#n): <error>` and returns no effects.
pub(crate) fn run_op(
    state: &mut AppState,
    spec: &CommandSpec,
    op: EngineOp,
    target: JobTarget,
    then: bool,
) -> Vec<Effect> {
    start(
        state,
        spec,
        target,
        op,
        PendingKind::Command {
            rewrite: spec.kind == CommandKind::Rewrite,
            then: if then { Then::Own } else { Then::None },
        },
        None,
    )
}

/// Runs the building command `spec` with "run and simplify" (Ctrl+Enter): the built node is
/// not appended; one Simplify job (default
/// options, [`simplify_op`]) starts on it, recording the building command's id, source,
/// selection and arguments — when it answers, each result is appended as the building
/// command's result, not put back (the kind carries `rewrite: false`, so [`Then::None`] does
/// exactly that).
pub(crate) fn run_built_then(
    state: &mut AppState,
    spec: &CommandSpec,
    built: Expr,
    target: JobTarget,
) -> Vec<Effect> {
    start(
        state,
        spec,
        target,
        simplify_op(built),
        PendingKind::Command {
            rewrite: false,
            then: Then::None,
        },
        None,
    )
}

/// `author.accept` of a trailing `=`: starts a Simplify job of `expr`, built from the
/// `algebra.simplify` spec `spec` exactly as [`command_op`] does; when it is done, `expr = result`
/// is appended as typed. The line is cleared and the mode is Home already. `parse_warning` is
/// the warning of the accepted line, carried on the job's target so the answer does not lose
/// it.
pub(crate) fn start_guess(
    state: &mut AppState,
    spec: &CommandSpec,
    expr: Expr,
    input: String,
    parse_warning: Option<String>,
) -> Vec<Effect> {
    guess_job(state, spec, expr, input, parse_warning, None)
}

/// The MCP `append` of a text with a trailing `=`: the guess job of [`start_guess`], with the
/// request's reply channel on the pending job — the new entry's `#n` line is replied when the
/// job answers (see [`engine_done`]); nothing is appended or replied before. `parse_warning` is
/// the appended text's warning, carried on the job's target as [`start_guess`] carries the
/// author line's, and on the reply plan so the replied line keeps it as its last `warning:`
/// line (see [`send_done_reply`]).
pub(crate) fn start_guess_mcp(
    state: &mut AppState,
    spec: &CommandSpec,
    expr: Expr,
    input: String,
    parse_warning: Option<String>,
    reply: Sender<McpReply>,
) -> Vec<Effect> {
    guess_job(state, spec, expr, input, parse_warning, Some(reply))
}

/// The trailing `=`'s guess job: a Simplify of `expr` decoded from the `algebra.simplify` spec
/// `spec`'s default arguments exactly as [`command_op`] does; when it is done,
/// `expr = result` is appended as typed. `parse_warning` rides on the job's target, shown
/// ahead of the engine's own message when the job answers, and on the MCP reply plan when
/// `mcp_reply` is given, so the replied line keeps it. `mcp_reply` rides on the pending
/// job's `mcp` plan when an MCP `append` started the job, so its reply channel gets the answer
/// in [`engine_done`].
fn guess_job(
    state: &mut AppState,
    spec: &CommandSpec,
    expr: Expr,
    input: String,
    parse_warning: Option<String>,
    mcp_reply: Option<Sender<McpReply>>,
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
            refs: Vec::new(),
            settings: state.session.settings().clone(),
            scope: Scope::of(&state.session, None),
            parse_warning,
        },
        op,
        kind,
        mcp_reply,
    )
}

/// `plot.add` through the engine (see [`plot::add`]): starts the ONE Simplify job
/// (default options, [`simplify_op`]) on the expanded expression `expr`, recorded as
/// [`PendingKind::Plot`] — the reply is plotted as the source entry's curve and nothing is
/// appended. The job runs in the `scope` `plot::add` built and keeps it on its target, so
/// the reply is expanded with the same definitions. Returns the job's one
/// [`Effect::RunEngine`]; when the session's settings do not evaluate, sets `Plot: <error>`
/// and returns no effects.
pub(crate) fn start_plot_simplify(
    state: &mut AppState,
    expr: Expr,
    source: Option<EntryId>,
    scope: Scope,
) -> Vec<Effect> {
    match request(
        state,
        simplify_op(expr),
        state.prefs.default_digits(),
        &scope,
    ) {
        Ok(request) => start_job(
            state,
            &CommandId::new("plot.add"),
            JobTarget {
                source,
                selection: None,
                args: BTreeMap::new(),
                refs: Vec::new(),
                settings: state.session.settings().clone(),
                scope,
                parse_warning: None,
            },
            PendingKind::Plot,
            request,
            None,
        ),
        Err(error) => {
            let reason = error.render(state.lang());
            state.error(plot_message(state, &reason));
            Vec::new()
        }
    }
}

/// The per-call knobs of an MCP run request: the job's own time limit and evaluation order
/// (the latter overriding the preference when given), and whether the run is transient.
#[derive(Clone, Copy, Debug)]
pub(crate) struct McpRunOptions {
    /// The job's time limit in milliseconds.
    pub(crate) time_limit_ms: u64,
    /// The evaluation order for this call, or `None` for the preference.
    pub(crate) order: Option<EvalOrder>,
    /// Reply without appending an entry to the session.
    pub(crate) transient: bool,
}

/// An MCP run request: starts the engine job for `op` with the per-call `options` — the
/// request's own time limit and, when given, evaluation order instead of the preferences —
/// recorded under the tool's `command` name on no source entry, with the input text's `#n`
/// references `refs` recorded in the results' provenance inputs; the answer goes to `reply`
/// when the job finishes (see [`engine_done`]). With `options.transient`, the answer is
/// replied as usual but no result lands as an entry. `parse_warning` is the warning of the
/// request's expression arguments, diagnosed before the job started: it rides on the reply
/// plan, so the engine reply's warning carries it ahead of the engine's own (see
/// [`send_done_reply`]); the job's target keeps none, so the status line is left as the engine
/// answered it. Returns the one [`Effect::RunEngine`];
/// when the session's settings do not evaluate, sets `<command>: <error>`, replies the error
/// on `reply` and returns no effects. While a job is pending the request is refused
/// instead: the busy message is replied on `reply`, the status line is left alone and no
/// effects are returned.
pub(crate) fn start_mcp(
    state: &mut AppState,
    op: EngineOp,
    command: &str,
    refs: Vec<EntryId>,
    options: McpRunOptions,
    parse_warning: Option<String>,
    reply: Sender<McpReply>,
) -> Vec<Effect> {
    if state.busy() {
        send(&reply, McpReply::Text(Err(BUSY_MESSAGE.to_owned())));
        return Vec::new();
    }
    // An MCP request's job takes the MCP's own default digits; the window's preference is the
    // default of a job it started.
    let style = reply_style(state, &op, MCP_DEFAULT_DIGITS);
    // An MCP request acts at the end of the session: no source entry, so the whole session's
    // definitions and declarations apply.
    let scope = Scope::of(&state.session, None);
    match request(state, op, MCP_DEFAULT_DIGITS, &scope) {
        Ok(mut engine_request) => {
            engine_request.time_limit_ms = options.time_limit_ms;
            if let Some(order) = options.order {
                engine_request.order = order;
            }
            start_job(
                state,
                &CommandId::new(command),
                JobTarget {
                    source: None,
                    selection: None,
                    args: BTreeMap::new(),
                    refs,
                    settings: state.session.settings().clone(),
                    scope,
                    parse_warning: None,
                },
                PendingKind::Command {
                    rewrite: false,
                    then: Then::None,
                },
                engine_request,
                Some(McpReplyPlan {
                    reply,
                    transient: options.transient,
                    style,
                    parse_warning,
                }),
            )
        }
        Err(error) => {
            let reason = error.render(state.lang());
            state.error(error_message(state, command, None, None, &reason));
            let _ = reply.send(McpReply::Text(Err(error.to_string())));
            Vec::new()
        }
    }
}

/// Whether an engine output counts as an answer: at least one result or a note.
pub(crate) fn has_answer(output: &EngineOutput) -> bool {
    !output.results.is_empty() || output.note.is_some()
}

/// `EngineDone(job, response)`: handles the result of the pending job `job`; any other job
/// changes nothing, and a job is handled only once (its pending entry is taken out). A
/// `Err(EngineError::Cancelled)` answer says `aborted` — with the original command's name
/// when a "run and simplify" chain is cancelled. An MCP request waiting on the job gets its
/// reply after the results have landed as entries, so it can name the first one: the engine
/// reply for a run request, the new entry's `#n` line as a text reply for a trailing-`=`
/// append (see [`send_done_reply`]). Returns
/// no effects, except when a chain continues: then the next Simplify job's one
/// [`Effect::RunEngine`].
pub(crate) fn engine_done(
    state: &mut AppState,
    registry: &Registry,
    job: JobId,
    response: EngineResponse,
) -> Vec<Effect> {
    let Some(pending) = take_pending(state, job) else {
        return Vec::new();
    };
    let mcp = pending.mcp.clone();
    // The answer replaces whatever the status line said while the job ran (the busy refusal).
    state.message = None;
    // A trailing-`=` append that started this job waits with a text reply, not the engine
    // reply of a run request.
    let guess = matches!(&pending.kind, PendingKind::Guess { .. });
    match response {
        Ok(output) if !has_answer(&output) => {
            let reason = state.tr("msg-no-result", "the engine gave no result");
            fail(state, registry, &pending, reason.as_str());
            send_done_reply(state, &mcp, guess, &Ok(output), None);
            Vec::new()
        }
        Ok(output) => {
            // A transient run lands no entry: the reply carries the output alone, with no
            // position, and the session (undo steps, selection) is left alone. Nothing else
            // consumes the output, so the reply gets it by move instead of a clone.
            let transient = mcp.as_ref().is_some_and(|plan| plan.transient);
            let (effects, first, reply_output) = if transient {
                (Vec::new(), None, mcp.as_ref().map(|_| output))
            } else {
                // The reply needs the output after `finish_ok` consumed it, so clone it only
                // when an MCP request is actually waiting for it.
                let reply_output = mcp.as_ref().map(|_| output.clone());
                let (effects, first) = finish_ok(state, registry, pending, output);
                (effects, first, reply_output)
            };
            if let Some(output) = reply_output {
                send_done_reply(state, &mcp, guess, &Ok(output), first);
            }
            effects
        }
        Err(EngineError::Cancelled) => {
            let reason = state.tr("msg-aborted", "aborted");
            fail(state, registry, &pending, reason.as_str());
            send_done_reply(state, &mcp, guess, &Err(EngineError::Cancelled), None);
            Vec::new()
        }
        Err(error) => {
            let reason = error.render(state.lang());
            fail(state, registry, &pending, &reason);
            send_done_reply(state, &mcp, guess, &Err(error), None);
            Vec::new()
        }
    }
}

/// Sends the reply of the finished job to the MCP request waiting on `mcp`, when there is one.
/// A run request's reply is the engine `response` with the number style the run asked for, plus
/// the first appended result entry's 1-based position when `first` landed as an entry; a
/// trailing-`=` append's reply is a text — the new entry's `#n` line when `first` landed, the
/// error's text otherwise. The plan's parse warning rides to the reply: an engine reply carries
/// it in the output's warning, ahead of the engine's own warning and joined as [`answer_message`]
/// joins them, and a trailing-`=` append's replied line carries it as its last `warning:` line.
/// Errors stay as they are.
fn send_done_reply(
    state: &AppState,
    mcp: &Option<McpReplyPlan>,
    guess: bool,
    response: &EngineResponse,
    first: Option<Result<EntryId, ParseErrorKind>>,
) {
    let Some(plan) = mcp else {
        return;
    };
    if guess {
        let text = match (response, first) {
            (Ok(_), Some(Ok(id))) => Ok(with_warning(
                entry_line(state, id),
                plan.parse_warning.as_deref(),
            )),
            (Ok(_), Some(Err(error))) => Err(error.to_string()),
            (Ok(_), None) => Err("the engine gave no result".to_owned()),
            (Err(error), _) => Err(error.to_string()),
        };
        send(&plan.reply, McpReply::Text(text));
    } else {
        let entry = first
            .and_then(Result::ok)
            .and_then(|id| state.session.position_of(id));
        // The request's parse warning goes ahead of the engine's own warning in the reply; the
        // note is not part of the warning, and an error stays as it is.
        let response = match response {
            Ok(output) => {
                let mut output = output.clone();
                let warning = output.warning.take().map(|text| text.to_string());
                output.warning = answer_message(plan.parse_warning.clone(), None, warning)
                    .map(|message| message.text.into());
                Ok(output)
            }
            Err(error) => Err(error.clone()),
        };
        send(
            &plan.reply,
            McpReply::Engine {
                response,
                entry,
                style: plan.style,
            },
        );
    }
}

/// `EngineUnavailable(job, reason)`: the pending job `job` could not run because there is no
/// engine; sets `<Name>(#n): engine not available: <reason>` — replied as a text error on the
/// channel of any MCP request waiting on the job. Any other job changes nothing.
pub(crate) fn engine_unavailable(
    state: &mut AppState,
    registry: &Registry,
    job: JobId,
    reason: &str,
) -> Vec<Effect> {
    if let Some(pending) = take_pending(state, job) {
        let error = format!("engine not available: {reason}");
        if let Some(plan) = &pending.mcp {
            send(&plan.reply, McpReply::Text(Err(error.clone())));
        }
        let shown = state.trf("msg-engine-unavailable", &[("reason", reason)], &error);
        fail(state, registry, &pending, shown.as_str());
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

/// Sets the message for the pending job's failure: `Plot: <error>` for a `plot.add`
/// Simplify job, else `<Name>(#n): <error>` (see [`error_message`]).
fn fail(
    state: &mut AppState,
    registry: &Registry,
    pending: &Pending,
    error: &(impl Display + ?Sized),
) {
    if let PendingKind::Plot = &pending.kind {
        state.error(plot_message(state, &error.to_string()));
        return;
    }
    let name = registry.display_name(pending.command.as_str());
    state.error(error_message(
        state,
        name,
        pending.target.source,
        pending.target.selection.as_ref(),
        error,
    ));
}

// ---------------------------------------------------------------- requests

/// Builds the request for `op` and starts the job `kind` for the command `spec` on what `target`
/// says — the source entry, the selected part and the arguments to record:
/// returns the one [`Effect::RunEngine`]. The job's fallback digits are the MCP's when an MCP
/// request started it (`mcp_reply` is `Some`), the window's preference otherwise. The reply plan
/// also takes the target's parse warning, so an MCP request's replied answer keeps it (see
/// [`send_done_reply`]). When the
/// session's settings do not evaluate, sets
/// `<Name>(#n): <error>` (see [`error_message`]) — replied on the request's channel when an MCP
/// request started the job, so it does not wait for an answer that never comes — and returns no
/// effects.
fn start(
    state: &mut AppState,
    spec: &CommandSpec,
    target: JobTarget,
    op: EngineOp,
    kind: PendingKind,
    mcp_reply: Option<Sender<McpReply>>,
) -> Vec<Effect> {
    // An MCP request's job takes the MCP's own default digits; the window's preference is the
    // default of a job it started.
    let default_digits = if mcp_reply.is_some() {
        MCP_DEFAULT_DIGITS
    } else {
        state.prefs.default_digits()
    };
    let mcp = mcp_reply.map(|reply| McpReplyPlan {
        reply,
        transient: false,
        style: reply_style(state, &op, default_digits),
        parse_warning: target.parse_warning.clone(),
    });
    match request(state, op, default_digits, &target.scope) {
        Ok(request) => start_job(state, &spec.id, target, kind, request, mcp),
        Err(error) => {
            let reason = error.render(state.lang());
            state.error(error_message(
                state,
                &spec.name,
                target.source,
                target.selection.as_ref(),
                &reason,
            ));
            if let Some(plan) = &mcp {
                send(&plan.reply, McpReply::Text(Err(error.to_string())));
            }
            Vec::new()
        }
    }
}

/// The engine request for `op` in the `scope` the command started with: its definitions as
/// the environment and the session's settings with its assumptions, so the declarations
/// reach the engine, and the preferred time limit. The significant digits fall back to
/// `default_digits`, the surface's own default when the session does not set `digits` — the
/// window's preference, or [`MCP_DEFAULT_DIGITS`] for a job an MCP request started. Off
/// base 10 an approximation is sent with enough decimal digits for its `digits` in the
/// output base, and so is the precision the settings carry; [`working_digits`] sends base
/// 10's digits unchanged. An assumption that does not parse is an error.
fn request(
    state: &AppState,
    op: EngineOp,
    default_digits: u32,
    scope: &Scope,
) -> Result<EngineRequest, EngineError> {
    let mut settings = state.session.settings().clone();
    settings.assumptions = scope.assumptions.clone();
    let radix_out = settings.radix_out;
    let op = match op {
        EngineOp::Approximate { expr, digits } => EngineOp::Approximate {
            expr,
            digits: working_digits(digits, radix_out),
        },
        op => op,
    };
    let mut eval = eval_settings(&settings, default_digits)?;
    eval.precision_digits = working_digits(eval.precision_digits, radix_out);
    Ok(EngineRequest {
        op,
        env: scope.env.clone(),
        settings: eval,
        time_limit_ms: state.prefs.time_limit_ms(),
        order: state.prefs.evaluation_order,
    })
}

/// The number style an MCP run's reply writes its results in: the session's output radix with
/// the digits the run asked for — an Approximate op's own digits (the call's, the session's
/// or the surface's default), else the session's `digits` or `default_digits`, as
/// [`display_style`] gives them.
pub(crate) fn reply_style(state: &AppState, op: &EngineOp, default_digits: u32) -> NumberStyle {
    match op {
        EngineOp::Approximate { digits, .. } => {
            NumberStyle::new(state.session.settings().radix_out, *digits)
        }
        _ => display_style(state.session.settings(), default_digits),
    }
}

/// Starts a job: takes the next job id, increments it, records the pending job — carrying the
/// waiting MCP request's `mcp` plan when an MCP request started the job, so the engine's
/// answer reaches the request's reply channel (see [`engine_done`]) — and returns the one
/// [`Effect::RunEngine`]. A second job is never started while one is pending: the callers
/// refuse an engine command while the app is busy — [`start_mcp`] replies the busy message on
/// the request's reply channel — except the "run and simplify" chain, which starts its next
/// Simplify job only after the previous job's answer took the pending entry out
/// (see [`simplify_next`]).
fn start_job(
    state: &mut AppState,
    command: &CommandId,
    target: JobTarget,
    kind: PendingKind,
    request: EngineRequest,
    mcp: Option<McpReplyPlan>,
) -> Vec<Effect> {
    let job = JobId(state.next_job);
    state.next_job += 1;
    state.pending = Some(Pending {
        job,
        command: command.clone(),
        target,
        kind,
        mcp,
    });
    vec![Effect::RunEngine(job, request)]
}

// ---------------------------------------------------------------- decoding the arguments

/// Simplify's options from the recorded choice labels: Auto/Collect/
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
/// Case-insensitive, so the form's labels (`Trivial`) and the MCP words (`trivial`) share it.
pub(crate) fn factor_amount(label: Option<&str>) -> FactorAmount {
    match label.map(str::to_lowercase).as_deref() {
        Some("trivial") => FactorAmount::Trivial,
        Some("squarefree") => FactorAmount::Squarefree,
        Some("radical") => FactorAmount::Radical,
        Some("complex") => FactorAmount::Complex,
        _ => FactorAmount::Rational,
    }
}

/// The `digits` argument as a `u32`; `None` when it is missing or negative.
fn digits(args: &BTreeMap<String, ArgValue>) -> Option<u32> {
    u32::try_from(int(args, "digits")?).ok()
}

// ---------------------------------------------------------------- results

/// The message of an engine answer, with the job's parse warning `parse_warning` prepended:
/// without one, the answer's own message (see [`Message::of_answer`]); with one, a warning —
/// the parse warning alone for a silent answer, else the parse warning joined with the engine's
/// warning or note by `; `. This is the status line's message, and — called with no note — the
/// warning field of an MCP engine reply, where the request's parse warning rides ahead of the
/// engine's own warning (see [`send_done_reply`]).
fn answer_message(
    parse_warning: Option<String>,
    note: Option<String>,
    warning: Option<String>,
) -> Option<Message> {
    match parse_warning {
        None => Message::of_answer(note, warning),
        Some(parse_warning) => {
            let text = match Message::of_answer(note, warning) {
                Some(message) => format!("{parse_warning}; {}", message.text),
                None => parse_warning,
            };
            Some(Message {
                kind: MessageKind::Warning,
                text,
            })
        }
    }
}

/// The pending job succeeded: what its results become — for a plain run, each result is
/// appended and highlighted (a Rewrite command that ran on a selected part puts it back
/// first, see [`put_back`]); for a trailing `=`, `expr = result` is appended as typed — and a
/// note or a warning goes to the message, the warning winning over the note of the same
/// answer, with the job's parse warning prepended (see [`answer_message`]). A "run and
/// simplify" chain instead continues: the
/// next Simplify job's one [`Effect::RunEngine`], or no effects when the chain ends (its carried
/// message is then shown, see [`end_chain`]). Also returns the first appended entry's id,
/// when the job appended one, or why a trailing `=` appended nothing.
fn finish_ok(
    state: &mut AppState,
    registry: &Registry,
    pending: Pending,
    output: EngineOutput,
) -> (Vec<Effect>, Option<Result<EntryId, ParseErrorKind>>) {
    let kind = pending.kind;
    let command = pending.command;
    let target = pending.target;
    match kind {
        PendingKind::Command { rewrite, then } => {
            let (effects, first) =
                finish_command(state, registry, &command, target, rewrite, then, output);
            (effects, first.map(Ok))
        }
        PendingKind::Guess { expr, input } => {
            let first = output
                .results
                .into_iter()
                .next()
                .map(|result| append_authored(state, eq(expr, result), Some(input)));
            if let Some(Err(error)) = &first {
                let name = registry.display_name(command.as_str());
                refused(state, name, &target, error);
            } else if let Some(message) = answer_message(
                target.parse_warning,
                rendered(state, output.note),
                rendered(state, output.warning),
            ) {
                state.set_message(message.kind, message.text);
            }
            (Vec::new(), first)
        }
        PendingKind::Plot => (finish_plot(state, &target, output), None),
    }
}

/// The pending plot job succeeded: its first result is plotted as
/// the source entry's curve through [`plot::add_simplified`], expanded with the definitions
/// and domain of the job's `target` scope — a parametric one through its range
/// form, anything else at once — and nothing is appended to the entries. With no result, sets
/// `Plot: the engine gave no result`. Returns no effects.
fn finish_plot(state: &mut AppState, target: &JobTarget, output: EngineOutput) -> Vec<Effect> {
    match output.results.into_iter().next() {
        Some(expr) => plot::add_simplified(
            state,
            expr,
            &target.scope,
            target.source,
            output.note,
            output.warning,
        ),
        None => {
            let reason = state.tr("msg-no-result", "the engine gave no result");
            state.error(plot_message(state, &reason));
        }
    }
    Vec::new()
}

/// The pending command job succeeded: appends its results per `then` and
/// returns the effects — none for a plain run and when the chain ends here, the next Simplify
/// job's one [`Effect::RunEngine`] when the chain continues — plus the first appended
/// entry's id, when this job appended one.
fn finish_command(
    state: &mut AppState,
    registry: &Registry,
    command: &CommandId,
    target: JobTarget,
    rewrite: bool,
    then: Then,
    output: EngineOutput,
) -> (Vec<Effect>, Option<EntryId>) {
    match then {
        // A plain run — and a building command's chained Simplify job, whose kind carries
        // rewrite: false (see run_built_then), so put_back leaves its results alone: each
        // result is put back (a Rewrite on a part) and appended, then the note or the warning
        // is shown, with the job's parse warning prepended.
        Then::None => {
            let mut first = None;
            for result in output.results {
                match put_back_and_append(state, command, &target, rewrite, result) {
                    Ok(id) => first = first.or(Some(id)),
                    Err(error) => {
                        refused(
                            state,
                            registry.display_name(command.as_str()),
                            &target,
                            &error,
                        );
                        return (Vec::new(), first);
                    }
                }
            }
            if let Some(message) = answer_message(
                target.parse_warning,
                rendered(state, output.note),
                rendered(state, output.warning),
            ) {
                state.set_message(message.kind, message.text);
            }
            (Vec::new(), first)
        }
        Then::Own => {
            // The command's own job answered: its raw results (the parts only, before any put
            // back) are simplified one at a time; the first Simplify job starts now, carrying
            // the answer's message with the job's parse warning prepended.
            let EngineOutput {
                results,
                note,
                warning,
            } = output;
            let message = answer_message(
                target.parse_warning.clone(),
                rendered(state, note),
                rendered(state, warning),
            );
            let raw: VecDeque<Expr> = results.into();
            (
                simplify_next(state, registry, command, target, rewrite, raw, message),
                None,
            )
        }
        Then::Simplifying { rest, message } => {
            // A Simplify job of the chain answered: its first result is put back (a Rewrite on
            // a part) and appended with the original command and arguments; then the next raw
            // result is simplified, or the chain ends.
            let message = carried_message(message, rendered(state, output.warning.clone()));
            let first = match output
                .results
                .into_iter()
                .next()
                .map(|result| put_back_and_append(state, command, &target, rewrite, result))
                .transpose()
            {
                Ok(first) => first,
                Err(error) => {
                    refused(
                        state,
                        registry.display_name(command.as_str()),
                        &target,
                        &error,
                    );
                    return (Vec::new(), None);
                }
            };
            let effects = simplify_next(state, registry, command, target, rewrite, rest, message);
            (effects, first)
        }
    }
}

/// `Plot: <reason>` in the interface language.
pub(crate) fn plot_message(state: &AppState, reason: &str) -> String {
    state.trf(
        "msg-plot-failed",
        &[("reason", reason)],
        &format!("Plot: {reason}"),
    )
}

/// Shows why the result of the command `name` run on `target` is not appended.
pub(crate) fn refused(
    state: &mut AppState,
    name: &str,
    target: &JobTarget,
    error: &ParseErrorKind,
) {
    let error = localize::parse_kind(state.lang(), error);
    state.error(error_message(
        state,
        name,
        target.source,
        target.selection.as_ref(),
        &error,
    ));
}

/// Puts the result `result` of a command run on `target` back into the source at the selection
/// (a Rewrite on a part, see [`put_back`]) and appends it as the command `command`'s result,
/// highlighted (see [`append_result`]). Returns the appended entry's id, or why the parser
/// refuses the whole expression.
fn put_back_and_append(
    state: &mut AppState,
    command: &CommandId,
    target: &JobTarget,
    rewrite: bool,
    result: Expr,
) -> Result<EntryId, ParseErrorKind> {
    let expr = put_back(
        state,
        target.source,
        target.selection.as_ref(),
        rewrite,
        result,
    );
    append_result(state, command, target, expr)
}

/// An engine text in the window's language.
pub(crate) fn rendered(state: &AppState, text: Option<Text>) -> Option<String> {
    text.map(|text| text.render(state.lang()))
}

/// The message a "run and simplify" chain carries on from the answering job's `warning`: the
/// carried one stays when it is a warning (the first warning wins) or when the job warns about
/// nothing (the first job's note stays); otherwise the job's warning becomes the carried
/// warning.
fn carried_message(carried: Option<Message>, warning: Option<String>) -> Option<Message> {
    match carried {
        Some(message) if message.kind == MessageKind::Warning => Some(message),
        _ => warning
            .map(|text| Message {
                kind: MessageKind::Warning,
                text,
            })
            .or(carried),
    }
}

/// Appends `expr` as the result of the command `command` run on `target` — recorded with the
/// source, the `#n` references, the selection, the arguments and the settings in its
/// provenance — and highlights it. Returns the appended entry's id, or why the parser refuses
/// the expression.
pub(crate) fn append_result(
    state: &mut AppState,
    command: &CommandId,
    target: &JobTarget,
    expr: Expr,
) -> Result<EntryId, ParseErrorKind> {
    state.append_command(
        expr,
        command,
        target
            .source
            .into_iter()
            .chain(target.refs.iter().copied())
            .collect(),
        target.args.clone(),
        target.selection.clone(),
        target.settings.clone(),
    )
}

/// Continues a "run and simplify" chain with the raw results `raw` still to
/// simplify: when there is none left, the chain ends ([`end_chain`], showing the carried
/// `message`). Otherwise the next one is taken out and a Simplify job with the default options
/// ([`simplify_op`]) starts on it — same command, source, selection and arguments, a new job
/// id — the kind [`Then::Simplifying`] holding the rest and the `message`; the app stays busy.
/// Returns that job's one [`Effect::RunEngine`].
fn simplify_next(
    state: &mut AppState,
    registry: &Registry,
    command: &CommandId,
    target: JobTarget,
    rewrite: bool,
    mut raw: VecDeque<Expr>,
    message: Option<Message>,
) -> Vec<Effect> {
    let Some(expr) = raw.pop_front() else {
        return end_chain(state, message);
    };
    let Some(spec) = registry.get(command.as_str()) else {
        return Vec::new();
    };
    start(
        state,
        spec,
        target,
        simplify_op(expr),
        PendingKind::Command {
            rewrite,
            then: Then::Simplifying { rest: raw, message },
        },
        None,
    )
}

/// The chain ends: the pending entry is already taken out, so the app is not busy any more;
/// the carried `message`, if any, is shown. Returns no effects.
fn end_chain(state: &mut AppState, message: Option<Message>) -> Vec<Effect> {
    if let Some(message) = message {
        state.set_message(message.kind, message.text);
    }
    Vec::new()
}

/// Puts the result `result` of a command run on the source entry `source` back into the
/// source's current expression at the selection `selection`: a Rewrite command (`rewrite`)
/// replaces only the selected part of a copy of the whole entry, kept nested. A
/// Build command's result — or a result whose source entry or part is gone — is the result
/// itself.
fn put_back(
    state: &AppState,
    source: Option<EntryId>,
    selection: Option<&Path>,
    rewrite: bool,
    result: Expr,
) -> Expr {
    if let Some(path) = selection
        && rewrite
        && let Some(expr) = source.and_then(|id| entry_expr_ref(state, id))
        && let Ok(whole) = expr.replace_at(path, result.clone())
    {
        whole
    } else {
        result
    }
}

/// The message when the command `name` run on `source` fails: `<Name>(#n): <error>` with the
/// source's current position — primed `<Name>(#n'): <error>` when it ran on a selected part
/// (`selection`) — `<Name>(#?): <error>` when the source is gone, and `<Name>: <error>` when
/// the job had no source (a trailing `=` on the author line, or a typed expression in a form's
/// expression field). The label is the session's
/// [`acas_session::Session::input_text`].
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
    let label = state.session.input_text(source, selection.is_some());
    format!("{name}({label}): {error}")
}
