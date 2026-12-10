//! The MCP tools: the seven `tools/call` entry points of the server — the six engine
//! operations plus `substitute`, which runs in the expression tree and never touches the
//! engine.
//!
//! Invariants: expression arguments parse with the server's session context (so `#n`
//! references and defined names work), engine jobs run one at a time on a blocking thread with
//! the engine slot locked, and a `notifications/cancelled` for the call cancels the job's
//! [`CancelToken`] — rmcp drops the cancelled call's reply itself.

use std::sync::{Arc, MutexGuard};

use acas_commands::AppState;
use acas_engine::{
    CancelToken, EngineError, EngineOp, EngineRequest, FactorAmount, SimplifyOptions,
};
use acas_expr::{Expr, Name, print_canonical, print_latex, substitute as substitute_expr};
use acas_session::Session;
use rmcp::{
    RoleServer,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock, ErrorData},
    schemars::JsonSchema,
    serde::Deserialize,
    service::RequestContext,
    tool, tool_router,
};

use crate::server::AkinoServer;

/// The per-call time limit of an engine job when the caller does not override it.
const DEFAULT_TIME_LIMIT_MS: u64 = 60_000;

/// The arguments of the `simplify` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SimplifyArgs {
    /// The expression to simplify, in the session's input syntax (`#n` is entry n).
    expr: String,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `expand` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ExpandArgs {
    /// The expression to expand.
    expr: String,
    /// The variables to expand with respect to; empty means all.
    #[serde(default)]
    vars: Option<Vec<String>>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `factor` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct FactorArgs {
    /// The expression to factor.
    expr: String,
    /// How far to factor: `trivial`, `squarefree`, `rational` (the default), `radical` or
    /// `complex`.
    #[serde(default)]
    amount: Option<String>,
    /// The variables to factor with respect to; empty means all.
    #[serde(default)]
    vars: Option<Vec<String>>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `approximate` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ApproximateArgs {
    /// The expression to approximate.
    expr: String,
    /// The number of significant digits (10 by default).
    #[serde(default)]
    digits: Option<u32>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `solve` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SolveArgs {
    /// The equation or system to solve (`expr` alone means `expr = 0`).
    expr: String,
    /// The unknowns; empty means the only free variable.
    #[serde(default)]
    vars: Option<Vec<String>>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `check` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct CheckArgs {
    /// The relation to decide.
    expr: String,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `substitute` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SubstituteArgs {
    /// The expression to substitute in.
    expr: String,
    /// The `[from, to]` pairs, substituted left to right.
    pairs: Vec<[String; 2]>,
}

/// The server's tools; [`AkinoServer::new`] builds the router from this impl.
#[tool_router(allow_empty, vis = "pub(crate)")]
impl AkinoServer {
    #[tool(
        description = "Simplify an expression with the engine; returns the canonical text and the LaTeX form of the result."
    )]
    async fn simplify(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SimplifyArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_op(
            &context,
            &args.expr,
            |expr| EngineOp::Simplify {
                expr,
                options: SimplifyOptions::default(),
            },
            args.time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Expand an expression, optionally with respect to the given variables; returns the canonical text and the LaTeX form."
    )]
    async fn expand(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<ExpandArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let vars = names(args.vars);
        self.run_op(
            &context,
            &args.expr,
            |expr| EngineOp::Expand { expr, vars },
            args.time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Factor an expression; `amount` is trivial, squarefree, rational (the default), radical or complex. Returns the canonical text and the LaTeX form."
    )]
    async fn factor(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<FactorArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let amount = factor_amount(args.amount.as_deref());
        let vars = names(args.vars);
        self.run_op(
            &context,
            &args.expr,
            |expr| EngineOp::Factor { expr, amount, vars },
            args.time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Approximate an expression to a number of significant digits (10 by default); returns the canonical text and the LaTeX form."
    )]
    async fn approximate(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<ApproximateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let digits = args.digits.unwrap_or(10);
        self.run_op(
            &context,
            &args.expr,
            |expr| EngineOp::Approximate { expr, digits },
            args.time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Solve an equation or system for the given variables; returns one result per solution, canonical text and LaTeX form."
    )]
    async fn solve(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SolveArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let vars = names(args.vars);
        self.run_op(
            &context,
            &args.expr,
            |expr| EngineOp::Solve { expr, vars },
            args.time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Decide whether a relation holds; returns the verdict with its reason, canonical text and LaTeX form."
    )]
    async fn check(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_op(&context, &args.expr, EngineOp::Check, args.time_limit_ms)
            .await
    }

    #[tool(
        description = "Substitute [from, to] pairs in an expression, in the expression tree itself (no engine job); returns the canonical text and the LaTeX form."
    )]
    async fn substitute(
        &self,
        Parameters(args): Parameters<SubstituteArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        let parse = |source: &str| parse_expr(&state.session, source);
        let expr = match parse(&args.expr) {
            Ok(expr) => expr,
            Err(result) => return Ok(result),
        };
        let mut pairs = Vec::with_capacity(args.pairs.len());
        for [from, to] in &args.pairs {
            let from = match parse(from) {
                Ok(expr) => expr,
                Err(result) => return Ok(result),
            };
            let to = match parse(to) {
                Ok(expr) => expr,
                Err(result) => return Ok(result),
            };
            pairs.push((from, to));
        }
        let result = substitute_expr(&expr, &pairs);
        Ok(success_result(&[result], None))
    }
}

impl AkinoServer {
    /// The locked session state, or a tool error when the lock is poisoned.
    fn locked_state(&self) -> Result<MutexGuard<'_, AppState>, CallToolResult> {
        self.state
            .lock()
            .map_err(|_| tool_error("the session state is unavailable"))
    }

    /// Builds the engine request for the operation `make` builds on `source` parsed with the
    /// session's parse context: the session's definitions as the environment, and its settings
    /// with its assumptions (an assumption that does not parse is a tool error). A parse error
    /// is a tool error too, so no engine request is made. The time limit defaults to
    /// [`DEFAULT_TIME_LIMIT_MS`].
    fn build_request(
        &self,
        source: &str,
        make: impl FnOnce(Expr) -> EngineOp,
        time_limit_ms: Option<u64>,
    ) -> Result<EngineRequest, CallToolResult> {
        let state = self.locked_state()?;
        let expr = parse_expr(&state.session, source)?;
        // The session's assumptions — the settings' own plus each declaration entry's — go
        // with the request, so the declarations reach the engine.
        let mut settings = state.session.settings().clone();
        settings.assumptions = state.session.assumptions();
        let settings = match acas_commands::eval_settings(&settings) {
            Ok(settings) => settings,
            Err(err) => return Err(tool_error(err.to_string())),
        };
        Ok(EngineRequest {
            op: make(expr),
            env: acas_commands::env_from(state.session.definitions()),
            settings,
            time_limit_ms: time_limit_ms.unwrap_or(DEFAULT_TIME_LIMIT_MS),
        })
    }

    /// Runs one engine operation for the calling tool: builds the request from `source` and the
    /// session, wires `notifications/cancelled` to the job's cancel token, runs the job on a
    /// blocking thread with the engine slot locked, and maps the response to the two-block tool
    /// result (canonical text, then LaTeX). An engine error is a tool error, not a protocol
    /// error.
    async fn run_op(
        &self,
        context: &RequestContext<RoleServer>,
        source: &str,
        make: impl FnOnce(Expr) -> EngineOp,
        time_limit_ms: Option<u64>,
    ) -> Result<CallToolResult, ErrorData> {
        let request = match self.build_request(source, make, time_limit_ms) {
            Ok(request) => request,
            Err(result) => return Ok(result),
        };
        // A cancelled request gets no reply (rmcp drops it), but the job must still stop, so
        // the request's cancellation token cancels the engine job from a detached task.
        let cancel = CancelToken::new();
        let cancel_on_notify = cancel.clone();
        let request_ct = context.ct.clone();
        tokio::spawn(async move {
            request_ct.cancelled().await;
            cancel_on_notify.cancel();
        });
        // The engine is synchronous, so the job runs on a blocking thread; the slot stays
        // locked for the whole job, which serializes concurrent tool calls.
        let engine = Arc::clone(&self.engine);
        let job = tokio::task::spawn_blocking(move || {
            let Ok(mut slot) = engine.lock() else {
                return Err(EngineError::Internal(
                    "the engine slot is unavailable".into(),
                ));
            };
            slot.run(&request, &cancel)
        });
        let response = match job.await {
            Ok(response) => response,
            Err(err) => Err(EngineError::Internal(format!(
                "the engine job did not finish: {err}"
            ))),
        };
        Ok(match response {
            Ok(output) => success_result(&output.results, output.note.as_deref()),
            Err(err) => tool_error(err.to_string()),
        })
    }
}

/// The two-block success result: the canonical texts of the results joined by newlines (with
/// the note on its own line when there is one), then their LaTeX forms.
fn success_result(results: &[Expr], note: Option<&str>) -> CallToolResult {
    let mut canonical = results
        .iter()
        .map(print_canonical)
        .collect::<Vec<_>>()
        .join("\n");
    if let Some(note) = note {
        if !canonical.is_empty() {
            canonical.push('\n');
        }
        canonical.push_str(note);
    }
    let latex = results
        .iter()
        .map(print_latex)
        .collect::<Vec<_>>()
        .join("\n");
    CallToolResult::success(vec![
        ContentBlock::text(canonical),
        ContentBlock::text(latex),
    ])
}

/// A tool error result with one text block.
fn tool_error(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

/// Parses `source` with the session's parse context; a parse error is a tool error.
fn parse_expr(session: &Session, source: &str) -> Result<Expr, CallToolResult> {
    acas_expr::parser::parse(source, &session.parse_context())
        .map_err(|err| tool_error(err.to_string()))
}

/// The variable names given as strings, as the engine's names; `None` means all (empty).
fn names(vars: Option<Vec<String>>) -> Vec<Name> {
    vars.unwrap_or_default()
        .into_iter()
        .map(Name::new)
        .collect()
}

/// The factor amount named by `amount`; anything unrecognized is the default Rational.
fn factor_amount(amount: Option<&str>) -> FactorAmount {
    match amount {
        Some("trivial") => FactorAmount::Trivial,
        Some("squarefree") => FactorAmount::Squarefree,
        Some("radical") => FactorAmount::Radical,
        Some("complex") => FactorAmount::Complex,
        _ => FactorAmount::Rational,
    }
}
