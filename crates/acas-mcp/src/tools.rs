//! The MCP tools: the twenty `tools/call` entry points of the server — the six engine
//! operations, the four calculus wrappers (`derivative`, `integrate`, `limit`, `taylor`)
//! that build the same unevaluated node the GUI's building commands build and run it as a
//! Simplify; `substitute`, which runs in the expression tree and never touches the engine;
//! `plot`, which samples a curve with acas-plot, adds it to the session's plot and returns
//! its SVG, also without an engine job; and the eight session tools (`append`, `entry`,
//! `entries`, `define`, `declare`, `reset`, `save`, `open`) that read and edit the session
//! itself.
//!
//! Invariants: expression arguments parse with the server's session context (so `#n`
//! references and defined names work), engine jobs run one at a time on a blocking thread with
//! the engine slot locked, a successful engine result lands as a session entry so a later `#n`
//! resolves to it, a `notifications/cancelled` for the call cancels the job's
//! [`CancelToken`] — rmcp drops the cancelled call's reply itself — and `save`/`open` touch
//! only `*.acas` files under the server process's working directory.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, MutexGuard};

use acas_commands::AppState;
use acas_engine::{
    CancelToken, EngineError, EngineOp, EngineRequest, FactorAmount, SimplifyOptions,
};
use acas_expr::{
    Expr, Head, Name,
    build::{declare as declare_expr, int, node, sym},
    names::LIMIT_DIRECTIONS,
    print_canonical, print_latex, substitute as substitute_expr,
};
use acas_plot::{CurveKind, View, svg::SvgCurve};
use acas_session::{Body, Curve, Entry, Provenance, Session};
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

/// The `plot` tool's curve colours, in curve order: the app's fixed plot palette as RGB
/// triples, so the returned SVG and a mirrored window's pane agree.
const PLOT_PALETTE: [[u8; 3]; 7] = [
    [0x42, 0x79, 0xE0],
    [0xE0, 0x51, 0x2E],
    [0x2C, 0xA0, 0x2C],
    [0x94, 0x6B, 0xC8],
    [0xE0, 0x9F, 0x3E],
    [0x00, 0x9E, 0xD0],
    [0xD5, 0x5E, 0x00],
];

/// One bound pair of the `plot` tool's default view: −10..10.
const DEFAULT_VIEW_BOUND: f64 = 10.0;

/// The `plot` tool's default picture size in pixels (width, height).
const DEFAULT_SIZE: (u32, u32) = (600, 400);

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

/// The arguments of the `derivative` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DerivativeArgs {
    /// The expression to differentiate, in the session's input syntax (`#n` is entry n).
    expr: String,
    /// The variable to differentiate with respect to.
    var: String,
    /// How many times to differentiate (1 by default).
    #[serde(default)]
    order: Option<u32>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `integrate` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct IntegrateArgs {
    /// The expression to integrate, in the session's input syntax (`#n` is entry n).
    expr: String,
    /// The variable to integrate with respect to.
    var: String,
    /// The lower bound of a definite integral; give both bounds or neither.
    #[serde(default)]
    lower: Option<String>,
    /// The upper bound of a definite integral; give both bounds or neither.
    #[serde(default)]
    upper: Option<String>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `limit` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct LimitArgs {
    /// The expression whose limit to take, in the session's input syntax (`#n` is entry n).
    expr: String,
    /// The variable to take the limit in.
    var: String,
    /// The point to approach, in the session's input syntax.
    at: String,
    /// The side to approach from: `left` or `right` (two-sided by default).
    #[serde(default)]
    side: Option<String>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
}

/// The arguments of the `taylor` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct TaylorArgs {
    /// The expression to expand, in the session's input syntax (`#n` is entry n).
    expr: String,
    /// The variable to expand in.
    var: String,
    /// The point to expand at, in the session's input syntax.
    at: String,
    /// The degree of the Taylor polynomial.
    degree: u32,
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

/// The arguments of the `plot` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct PlotArgs {
    /// The expression to plot, in the session's input syntax (`#n` is entry n).
    expr: String,
    /// The left edge of the view, in data coordinates (-10 by default).
    #[serde(default)]
    xmin: Option<f64>,
    /// The right edge of the view, in data coordinates (10 by default).
    #[serde(default)]
    xmax: Option<f64>,
    /// The bottom edge of the view, in data coordinates (-10 by default).
    #[serde(default)]
    ymin: Option<f64>,
    /// The top edge of the view, in data coordinates (10 by default).
    #[serde(default)]
    ymax: Option<f64>,
    /// The picture's width in pixels (600 by default).
    #[serde(default)]
    width: Option<u32>,
    /// The picture's height in pixels (400 by default).
    #[serde(default)]
    height: Option<u32>,
}

/// The arguments of the `append` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct AppendArgs {
    /// The expression to append as a new session entry, in the session's input syntax.
    expr: String,
}

/// The arguments of the `entry` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct EntryArgs {
    /// The 1-based position of the entry to show (`#n`).
    n: u32,
}

/// The arguments of the `entries` tool: none.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct EntriesArgs {}

/// The arguments of the `define` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DefineArgs {
    /// The left side of the definition: a name (`a`) or a function head (`f(x, y)`).
    lhs: String,
    /// The right side: the value the name is defined as.
    rhs: String,
}

/// The arguments of the `declare` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DeclareArgs {
    /// The name to declare.
    name: String,
    /// The domain to declare it in: real, complex, integer, positive, nonnegative, negative or
    /// nonpositive.
    domain: String,
}

/// The arguments of the `reset` tool: none.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ResetArgs {}

/// The arguments of the `save` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SaveArgs {
    /// The `*.acas` file to write the session to; only paths under the server's working
    /// directory are accepted.
    path: String,
}

/// The arguments of the `open` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct OpenArgs {
    /// The `*.acas` session file to load as the new session; only paths under the server's
    /// working directory are accepted.
    path: String,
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
            "simplify",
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
            "expand",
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
            "factor",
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
            "approximate",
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
            "solve",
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
        self.run_op(
            &context,
            "check",
            &args.expr,
            EngineOp::Check,
            args.time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Differentiate an expression with respect to a variable, `order` times (1 by default); returns the canonical text and the LaTeX form of the result."
    )]
    async fn derivative(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<DerivativeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let DerivativeArgs {
            expr,
            var,
            order,
            time_limit_ms,
        } = args;
        let order = u64::from(order.unwrap_or(1));
        self.run_calculus(
            &context,
            "derivative",
            move |session| {
                let f = parse_expr(session, &expr)?;
                Ok(node(Head::Diff, vec![f, sym(&var), int(order)]))
            },
            time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Integrate an expression with respect to a variable, definite when both `lower` and `upper` are given; returns the canonical text and the LaTeX form of the result."
    )]
    async fn integrate(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<IntegrateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let IntegrateArgs {
            expr,
            var,
            lower,
            upper,
            time_limit_ms,
        } = args;
        // A definite integral needs both bounds, so one bound alone is a tool error rather
        // than a silently indefinite integral.
        let bounds = match (lower, upper) {
            (Some(lower), Some(upper)) => Some((lower, upper)),
            (None, None) => None,
            _ => {
                return Ok(tool_error(
                    "give both lower and upper, or neither for an indefinite integral",
                ));
            }
        };
        self.run_calculus(
            &context,
            "integrate",
            move |session| {
                let f = parse_expr(session, &expr)?;
                let mut children = vec![f, sym(&var)];
                if let Some((lower, upper)) = &bounds {
                    children.push(parse_expr(session, lower)?);
                    children.push(parse_expr(session, upper)?);
                }
                Ok(node(Head::Integral, children))
            },
            time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Take the limit of an expression in a variable at a point, one-sided when `side` is `left` or `right`; returns the canonical text and the LaTeX form of the result."
    )]
    async fn limit(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<LimitArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let LimitArgs {
            expr,
            var,
            at,
            side,
            time_limit_ms,
        } = args;
        // Any side but left or right is a tool error, so a typo does not silently become a
        // two-sided limit.
        let side = match side {
            Some(side) => match LIMIT_DIRECTIONS
                .iter()
                .find(|direction| side.eq_ignore_ascii_case(direction))
            {
                Some(direction) => Some(*direction),
                None => {
                    return Ok(tool_error(format!(
                        "unknown side \"{side}\": expected left or right"
                    )));
                }
            },
            None => None,
        };
        self.run_calculus(
            &context,
            "limit",
            move |session| {
                let f = parse_expr(session, &expr)?;
                let mut children = vec![f, sym(&var), parse_expr(session, &at)?];
                if let Some(side) = side {
                    children.push(sym(side));
                }
                Ok(node(Head::Limit, children))
            },
            time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Expand an expression as a Taylor polynomial in a variable at a point to a degree; returns the canonical text and the LaTeX form of the result."
    )]
    async fn taylor(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<TaylorArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let TaylorArgs {
            expr,
            var,
            at,
            degree,
            time_limit_ms,
        } = args;
        let degree = u64::from(degree);
        self.run_calculus(
            &context,
            "taylor",
            move |session| {
                let f = parse_expr(session, &expr)?;
                Ok(node(
                    Head::Taylor,
                    vec![f, sym(&var), parse_expr(session, &at)?, int(degree)],
                ))
            },
            time_limit_ms,
        )
        .await
    }

    #[tool(
        description = "Substitute [from, to] pairs in an expression, in the expression tree itself (no engine job); returns the canonical text and the LaTeX form."
    )]
    async fn substitute(
        &self,
        Parameters(args): Parameters<SubstituteArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut state = match self.locked_state() {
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
        // Like an engine result, the substituted result lands as a session entry, so a later
        // `#n` in any tool resolves to it.
        let provenance = command_provenance("substitute", &state.session);
        state.session.append(result.clone(), None, provenance);
        Ok(success_result(&[result], None))
    }

    #[tool(
        description = "Plot an expression over the given view: sample it with acas-plot, add it as a curve of the session's plot (so a mirrored window shows it) and return the curve's line and the SVG picture; no engine job runs."
    )]
    async fn plot(
        &self,
        Parameters(args): Parameters<PlotArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        let expr = match parse_expr(&state.session, &args.expr) {
            Ok(expr) => expr,
            Err(result) => return Ok(result),
        };
        // Definitions expand first, so a defined name plots as its value; any failure is a
        // tool error and adds no curve.
        let expanded = match acas_commands::env_from(state.session.definitions()).expand(&expr) {
            Ok(expanded) => expanded,
            Err(err) => return Ok(tool_error(err.to_string())),
        };
        let kind = match acas_plot::classify(&expanded) {
            Ok(kind) => kind,
            Err(err) => return Ok(tool_error(err.to_string())),
        };
        // A parametric curve needs a parameter range the tool does not take, so it is refused
        // rather than sampled over a made-up range.
        if !matches!(kind, CurveKind::Explicit { .. }) {
            return Ok(tool_error("parametric curves need a parameter range"));
        }
        let angle = acas_commands::plot_angle(state.session.settings().angle_unit);
        let compiled = match acas_plot::compile_curve(&kind, angle) {
            Ok(compiled) => compiled,
            Err(err) => return Ok(tool_error(err.to_string())),
        };
        let view = View {
            x: view_axis(args.xmin, args.xmax),
            y: view_axis(args.ymin, args.ymax),
        };
        // A view needs min < max on both axes, so reversed or empty bounds are a tool error.
        if view.x.0 >= view.x.1 || view.y.0 >= view.y.1 {
            return Ok(tool_error("the view needs xmin < xmax and ymin < ymax"));
        }
        let size = (
            args.width.unwrap_or(DEFAULT_SIZE.0),
            args.height.unwrap_or(DEFAULT_SIZE.1),
        );
        // An explicit curve samples across the view's x range.
        let polylines = compiled.sample(view.x, &view, size);
        // The curve lands in the session before the response is built, so its reported
        // position is the 1-based count of curves and its colour follows that position.
        let index = state.session.curves().len();
        state.session.add_curve(Curve {
            expr: expanded,
            source: None,
            range: None,
        });
        let svg = acas_plot::svg::render(
            &[SvgCurve {
                polylines,
                rgb: PLOT_PALETTE[index % PLOT_PALETTE.len()],
                label: args.expr.clone(),
            }],
            &view,
            size,
            true,
        );
        Ok(CallToolResult::success(vec![
            ContentBlock::text(format!("curve #{}: {}", index + 1, args.expr)),
            ContentBlock::text(svg),
        ]))
    }

    #[tool(
        description = "Append an expression as a new session entry and return its `#n` line; a parse error is a tool error and adds nothing."
    )]
    async fn append(
        &self,
        Parameters(args): Parameters<AppendArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        let expr = match parse_expr(&state.session, &args.expr) {
            Ok(expr) => expr,
            Err(result) => return Ok(result),
        };
        Ok(append_authored(&mut state.session, expr, Some(args.expr)))
    }

    #[tool(
        description = "Show the session entry at the 1-based position `n` (its `#n` line); an unknown position is a tool error."
    )]
    async fn entry(
        &self,
        Parameters(args): Parameters<EntryArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        let n = args.n as usize;
        match state.session.by_position(n) {
            Some(entry) => Ok(CallToolResult::success(vec![ContentBlock::text(
                entry_text(n, entry),
            )])),
            None => Ok(tool_error(format!("no entry #{n}"))),
        }
    }

    #[tool(
        description = "List every session entry in order, one `#n` line each; an empty session is an empty list."
    )]
    async fn entries(
        &self,
        Parameters(_args): Parameters<EntriesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        let text = state
            .session
            .entries()
            .iter()
            .enumerate()
            .map(|(i, entry)| entry_text(i + 1, entry))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }

    #[tool(
        description = "Define `lhs := rhs` as a new session entry, so later expressions can use the name; returns the entry's `#n` line."
    )]
    async fn define(
        &self,
        Parameters(args): Parameters<DefineArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        let text = format!("{} := {}", args.lhs, args.rhs);
        let expr = match parse_expr(&state.session, &text) {
            Ok(expr) => expr,
            Err(result) => return Ok(result),
        };
        Ok(append_authored(&mut state.session, expr, Some(text)))
    }

    #[tool(
        description = "Declare a name's domain — real, complex, integer, positive, nonnegative, negative or nonpositive — as a session entry, so the engine assumes it; returns the entry's `#n` line."
    )]
    async fn declare(
        &self,
        Parameters(args): Parameters<DeclareArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        // The sign domains are intervals of the real line, so they declare `real` plus the
        // interval; anything else is a tool error listing what is accepted.
        let domain = args.domain.to_lowercase();
        let expr = match domain.as_str() {
            "real" | "complex" | "integer" => declare_expr(&args.name, &domain, "all"),
            "positive" | "nonnegative" | "negative" | "nonpositive" => {
                declare_expr(&args.name, "real", &domain)
            }
            _ => {
                return Ok(tool_error(format!(
                    "unknown domain \"{}\": expected real, complex, integer, positive, nonnegative, negative or nonpositive",
                    args.domain
                )));
            }
        };
        let mut state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        Ok(append_authored(&mut state.session, expr, None))
    }

    #[tool(
        description = "Reset the session to empty: every entry, definition and declaration is gone."
    )]
    async fn reset(
        &self,
        Parameters(_args): Parameters<ResetArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        state.session = Session::new();
        Ok(CallToolResult::success(vec![ContentBlock::text(
            "session reset",
        )]))
    }

    #[tool(
        description = "Save the session to a `*.acas` file under the server's working directory; any other path is refused. Returns the entry count and the path."
    )]
    async fn save(
        &self,
        Parameters(args): Parameters<SaveArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = match session_path(&args.path) {
            Ok(path) => path,
            Err(result) => return Ok(result),
        };
        let state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        // The write failure is a tool error (a full disk, a vanished directory), not a
        // protocol error.
        match state.session.save_to(&path) {
            Ok(()) => Ok(CallToolResult::success(vec![ContentBlock::text(format!(
                "saved {} entries to {}",
                state.session.entries().len(),
                args.path
            ))])),
            Err(err) => Ok(tool_error(err.to_string())),
        }
    }

    #[tool(
        description = "Load a `*.acas` session file under the server's working directory as the new session; any other path is refused. Returns the entry count and the path."
    )]
    async fn open(
        &self,
        Parameters(args): Parameters<OpenArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let path = match session_path(&args.path) {
            Ok(path) => path,
            Err(result) => return Ok(result),
        };
        // The file is read before the state lock is taken, so the lock is not held during IO;
        // a missing or malformed file is a tool error and leaves the session untouched.
        let session = match Session::load_from(&path) {
            Ok(session) => session,
            Err(err) => return Ok(tool_error(err.to_string())),
        };
        let mut state = match self.locked_state() {
            Ok(state) => state,
            Err(result) => return Ok(result),
        };
        let count = session.entries().len();
        state.session = session;
        Ok(CallToolResult::success(vec![ContentBlock::text(format!(
            "opened {}: {} entries",
            args.path, count
        ))]))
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
    /// session's parse context; see [`AkinoServer::build_request_op`].
    fn build_request(
        &self,
        source: &str,
        make: impl FnOnce(Expr) -> EngineOp,
        time_limit_ms: Option<u64>,
    ) -> Result<EngineRequest, CallToolResult> {
        self.build_request_op(
            |session| Ok(make(parse_expr(session, source)?)),
            time_limit_ms,
        )
    }

    /// Builds the engine request with `make` building the operation from the session itself —
    /// for the tools that parse several arguments into one node: the session's definitions as
    /// the environment, and its settings with its assumptions (an assumption that does not
    /// parse is a tool error). A parse error in `make` is a tool error too, so no engine
    /// request is made. The time limit defaults to [`DEFAULT_TIME_LIMIT_MS`].
    fn build_request_op(
        &self,
        make: impl FnOnce(&Session) -> Result<EngineOp, CallToolResult>,
        time_limit_ms: Option<u64>,
    ) -> Result<EngineRequest, CallToolResult> {
        let state = self.locked_state()?;
        let op = make(&state.session)?;
        // The session's assumptions — the settings' own plus each declaration entry's — go
        // with the request, so the declarations reach the engine.
        let mut settings = state.session.settings().clone();
        settings.assumptions = state.session.assumptions();
        let settings = match acas_commands::eval_settings(&settings) {
            Ok(settings) => settings,
            Err(err) => return Err(tool_error(err.to_string())),
        };
        Ok(EngineRequest {
            op,
            env: acas_commands::env_from(state.session.definitions()),
            settings,
            time_limit_ms: time_limit_ms.unwrap_or(DEFAULT_TIME_LIMIT_MS),
        })
    }

    /// Runs one engine operation for the calling tool `tool_name`: builds the request from
    /// `source` and the session, then runs it with [`AkinoServer::run_request`].
    async fn run_op(
        &self,
        context: &RequestContext<RoleServer>,
        tool_name: &str,
        source: &str,
        make: impl FnOnce(Expr) -> EngineOp,
        time_limit_ms: Option<u64>,
    ) -> Result<CallToolResult, ErrorData> {
        let request = match self.build_request(source, make, time_limit_ms) {
            Ok(request) => request,
            Err(result) => return Ok(result),
        };
        self.run_request(context, tool_name, request).await
    }

    /// Runs one of the calculus wrapper tools `tool_name`: `build` parses the tool's arguments
    /// with the session's parse context and returns the unevaluated calculus node — the same
    /// node the GUI's building commands append for a later Simplify — which runs here as a
    /// [`EngineOp::Simplify`], then with [`AkinoServer::run_request`].
    async fn run_calculus(
        &self,
        context: &RequestContext<RoleServer>,
        tool_name: &str,
        build: impl FnOnce(&Session) -> Result<Expr, CallToolResult>,
        time_limit_ms: Option<u64>,
    ) -> Result<CallToolResult, ErrorData> {
        let request = match self.build_request_op(
            |session| {
                Ok(EngineOp::Simplify {
                    expr: build(session)?,
                    options: SimplifyOptions::default(),
                })
            },
            time_limit_ms,
        ) {
            Ok(request) => request,
            Err(result) => return Ok(result),
        };
        self.run_request(context, tool_name, request).await
    }

    /// Runs the built engine `request` for the calling tool `tool_name`: wires
    /// `notifications/cancelled` to the job's cancel token, runs the job on a blocking
    /// thread with the engine slot locked, and maps the response to the two-block tool result
    /// (canonical text, then LaTeX). A successful response's results also land as session
    /// entries with the tool's command provenance, so a later `#n` resolves to them — the
    /// state lock is taken again for that, because it is not held during the blocking engine
    /// run. An engine error is a tool error, not a protocol error.
    async fn run_request(
        &self,
        context: &RequestContext<RoleServer>,
        tool_name: &str,
        request: EngineRequest,
    ) -> Result<CallToolResult, ErrorData> {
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
            Ok(output) => {
                // Each result lands as a session entry with the tool's command provenance, so
                // a later `#n` in any tool resolves to it. The state lock is not held during
                // the blocking engine run, so it is taken again here.
                if let Ok(mut state) = self.state.lock() {
                    let provenance = command_provenance(tool_name, &state.session);
                    for result in &output.results {
                        state
                            .session
                            .append(result.clone(), None, provenance.clone());
                    }
                }
                success_result(&output.results, output.note.as_deref())
            }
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

/// The `*.acas` path a `save`/`open` argument resolves to: the file must carry the `acas`
/// extension and, after lexical normalization against the working directory, stay under the
/// server process's CWD — so an absolute path elsewhere, a `..` escape or a non-`.acas` file is
/// refused before any file is touched.
fn session_path(path: &str) -> Result<PathBuf, CallToolResult> {
    let candidate = Path::new(path);
    if candidate.extension() != Some(OsStr::new("acas")) {
        return Err(tool_error(format!("\"{path}\" is not an .acas file")));
    }
    // `absolute` joins the CWD and drops `.` components, but on Unix it keeps `..`, so the
    // lexical normalization below is what lets the prefix check refuse a relative path that
    // climbs out of the working directory.
    let absolute = std::path::absolute(candidate)
        .map_err(|err| tool_error(format!("cannot resolve \"{path}\": {err}")))?;
    let normalized = normalize_lexically(&absolute);
    let cwd = std::env::current_dir()
        .map_err(|err| tool_error(format!("cannot read the working directory: {err}")))?;
    // `current_dir` is already absolute and canonical on a normal setup; canonicalizing again
    // keeps the prefix check right if the CWD is reached through a symlink.
    let cwd = std::fs::canonicalize(&cwd).unwrap_or(cwd);
    if !normalized.starts_with(&cwd) {
        return Err(tool_error(format!(
            "\"{path}\" is outside the working directory {}",
            cwd.display()
        )));
    }
    Ok(normalized)
}

/// Lexically normalizes `path`: `.` components are dropped and each `..` cancels the
/// preceding component — at the root it stays at the root, in a relative path a leading `..`
/// is kept — so no `.`/`..` is left in the result.
fn normalize_lexically(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() && !out.has_root() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The command provenance of a tool's result entry: which tool produced it, no input entries
/// and the session settings in effect.
fn command_provenance(command: &str, session: &Session) -> Provenance {
    Provenance::Command {
        command: command.to_string(),
        inputs: Vec::new(),
        selection: None,
        args: BTreeMap::new(),
        settings: session.settings().clone(),
    }
}

/// Appends `expr` as a new authored session entry, typed as `input` when it was typed, and
/// returns its `#n` line as the tool result. The new entry's position is one past the current
/// end, so the line is built before the append moves the expression and the input.
fn append_authored(session: &mut Session, expr: Expr, input: Option<String>) -> CallToolResult {
    let n = session.entries().len() + 1;
    let line = entry_line(n, &print_canonical(&expr), input.as_deref());
    session.append(expr, input, Provenance::Authored);
    CallToolResult::success(vec![ContentBlock::text(line)])
}

/// One entry's `#n: <body>` line, with ` (typed: <input>)` appended when it was typed.
fn entry_line(n: usize, body: &str, input: Option<&str>) -> String {
    let mut line = format!("#{n}: {body}");
    if let Some(input) = input {
        line.push_str(" (typed: ");
        line.push_str(input);
        line.push(')');
    }
    line
}

/// One entry's `#n` line from the entry itself: the canonical text of its expression or its
/// comment text, plus the typed text when it has any.
fn entry_text(n: usize, entry: &Entry) -> String {
    let body = match &entry.body {
        Body::Expr(expr) => print_canonical(expr),
        Body::Comment(text) => text.clone(),
    };
    entry_line(n, &body, entry.input.as_deref())
}

/// Parses `source` with the session's parse context; a parse error is a tool error.
fn parse_expr(session: &Session, source: &str) -> Result<Expr, CallToolResult> {
    acas_expr::parser::parse(source, &session.parse_context())
        .map_err(|err| tool_error(err.to_string()))
}

/// One axis of the `plot` tool's view from its optional bounds; each end defaults on its own,
/// so giving only `xmin` still leaves `xmax` at the default.
fn view_axis(lo: Option<f64>, hi: Option<f64>) -> (f64, f64) {
    (
        lo.unwrap_or(-DEFAULT_VIEW_BOUND),
        hi.unwrap_or(DEFAULT_VIEW_BOUND),
    )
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
