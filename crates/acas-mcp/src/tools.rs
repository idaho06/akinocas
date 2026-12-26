//! The MCP tools: the `tools/call` entry points of the server. Every tool builds an
//! [`McpRequestKind`] and sends it through the server's backend — headless, the server applies it
//! in-process with `update()` and its own engine; windowed, the app drains it from the request
//! channel — and maps the [`McpReply`] back to the tool result: the engine operations
//! (`simplify`, `expand`, `factor`, `approximate`, `solve`, `solve_general`, `check`) and the
//! calculus wrappers (`derivative`, `integrate`, `limit`, `taylor`, `sum`, `prod`) as
//! `RunOp` requests whose engine reply becomes the one-block canonical-text result
//! (`format: "text"` gives the two-block canonical+LaTeX result), `substitute` and `parse` (the
//! three printed forms, no entry, no engine job) and the session tools (`append`, `entry`, `steps`, `entries`,
//! `define`, `declare`, `declare_function`, `declare_vector`, `declare_matrix`, `reset`, `undo`,
//! `redo`, `save`, `open`, `library`, `settings`, `set_setting`) as text replies, `plot` as a `PlotAdd`
//! whose reply is the curves' line (`format: "text"` adds their SVG picture; a `transient plot: …`
//! line names the expressions when `transient`
//! added the curves without entries, and with `set_view` the requested view written into the
//! session's plot view, so a mirrored window pane shows the same region), and `screenshot` as a
//! `Screenshot` whose reply is the one PNG image block of the window, the entries pane or the
//! plot pane. The engine tools and `plot` also take an optional `format` argument —
//! `compact` (the default: the one text block), `text` (the canonical block plus the LaTeX
//! block, for `plot` the curves line plus the SVG) or `json` (the compact text block plus a
//! machine-readable `structuredContent` object): for an engine tool the result
//! entry's `#n`, the canonical, LaTeX and MathML forms, the note and the warning, for `plot`
//! the curves, the expressions and the SVG. With the session's `radix_out` other than 10, an
//! engine reply keeps its base-10 canonical text and adds one `base N: …` line per result, the
//! LaTeX and MathML forms are written in that base, and the `json` reply's `structuredContent`
//! carries a `radix` object with the results' texts in that base (`null` in base 10).
//!
//! Invariants: a `notifications/cancelled` for the call stops the pending job — the headless
//! backend's [`CancelToken`], or a `CancelRun` request after the windowed one — and rmcp drops
//! the cancelled call's reply itself; and `save`/`open` touch only `*.acas` files under the
//! server process's working directory, with symbolic links resolved first — the resolved path
//! is checked before the file is used.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use acas_commands::{McpOp, McpReply, McpRequest, McpRequestKind, ReplyTx};
use acas_engine::{
    Branch, CancelToken, EngineOutput, EvalOrder, LogMode, SimplifyOptions, TrigMode,
};
use acas_expr::radix::RADIX_TEN;
use acas_expr::{
    Expr, MathTheme, NumberStyle, print_canonical, print_canonical_in, print_latex_in,
    print_mathml_in,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rmcp::{
    RoleServer,
    handler::server::{common::FromContextPart, tool::ToolCallContext},
    model::{CallToolResult, ContentBlock, ErrorData},
    schemars::{JsonSchema, Schema, SchemaGenerator},
    serde::{Deserialize, de::DeserializeOwned},
    service::RequestContext,
    tool, tool_router,
};
use serde_json::{Value, json};
use tracing::debug;

use crate::DEFAULT_TIME_LIMIT_MS;
use crate::args::{InputText, texts};
use crate::server::{AkinoServer, Backend};

/// The reply format of an engine or plot tool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde", rename_all = "lowercase")]
#[schemars(crate = "rmcp::schemars")]
enum ReplyFormat {
    /// The one text block only: the canonical text of an engine result, or the `curves #n: …`
    /// line of a plot (the picture is still drawn in a mirrored window). The default.
    #[default]
    Compact,
    /// The canonical text block then the LaTeX block (for `plot`: the curves line then the SVG).
    Text,
    /// The compact text block plus a machine-readable `structuredContent` object, which still
    /// holds the LaTeX, MathML and SVG.
    Json,
}

/// The `evaluation_order` argument of `simplify` and `expand`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde", rename_all = "snake_case")]
#[schemars(crate = "rmcp::schemars")]
enum EvaluationOrderArg {
    /// The whole expression goes to the engine at once.
    Whole,
    /// Every sub-expression is reduced before its parent; a time limit or an error returns the
    /// partially evaluated tree with a partial-result note.
    InnermostFirst,
}

impl From<EvaluationOrderArg> for EvalOrder {
    fn from(arg: EvaluationOrderArg) -> Self {
        match arg {
            EvaluationOrderArg::Whole => EvalOrder::Whole,
            EvaluationOrderArg::InnermostFirst => EvalOrder::InnermostFirst,
        }
    }
}

/// The `trig` argument of `simplify`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde", rename_all = "snake_case")]
#[schemars(crate = "rmcp::schemars")]
enum TrigArg {
    /// Leave the choice to the engine (the default).
    #[default]
    Auto,
    /// Combine products and powers of sines and cosines into sums of angles.
    Collect,
    /// Expand functions of sums and multiples of angles into sines and cosines.
    Expand,
}

impl From<TrigArg> for TrigMode {
    fn from(arg: TrigArg) -> Self {
        match arg {
            TrigArg::Auto => TrigMode::Auto,
            TrigArg::Collect => TrigMode::Collect,
            TrigArg::Expand => TrigMode::Expand,
        }
    }
}

/// The `log` argument of `simplify`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde", rename_all = "snake_case")]
#[schemars(crate = "rmcp::schemars")]
enum LogArg {
    /// Leave the choice to the engine (the default).
    #[default]
    Auto,
    /// Split logarithms of products and powers into sums of logarithms.
    Expand,
    /// Combine sums of logarithms into one.
    Collect,
}

impl From<LogArg> for LogMode {
    fn from(arg: LogArg) -> Self {
        match arg {
            LogArg::Auto => LogMode::Auto,
            LogArg::Expand => LogMode::Expand,
            LogArg::Collect => LogMode::Collect,
        }
    }
}

/// The `branch` argument of `simplify` and the calculus tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde", rename_all = "snake_case")]
#[schemars(crate = "rmcp::schemars")]
enum BranchArg {
    /// The principal value (the default): `(-8)^(1/3)` is `1 + sqrt(3)*i`.
    #[default]
    Principal,
    /// The real value where there is one: `(-8)^(1/3)` is `-2`.
    Real,
    /// Any branch.
    Any,
}

impl From<BranchArg> for Branch {
    fn from(arg: BranchArg) -> Self {
        match arg {
            BranchArg::Principal => Branch::Principal,
            BranchArg::Real => Branch::Real,
            BranchArg::Any => Branch::Any,
        }
    }
}

/// The schema description of the `branch` argument, shared by every tool that takes one.
const BRANCH_ARG_DESCRIPTION: &str = "The Branch option: `principal` (the default; `(-8)^(1/3)` is `1 + sqrt(3)*i`), `real` (the real root where one exists: `-2`) or `any`.";

/// The sentence the calculus tools' descriptions append about the `branch` argument.
const BRANCH_ARG_SENTENCE: &str = " The `branch` argument (`principal`, `real` or `any`) sets the Branch option of the final simplify.";

/// The per-call options of an engine tool.
#[derive(Clone, Copy, Debug)]
struct CallOptions {
    /// The job's time limit in milliseconds, or the default.
    time_limit_ms: Option<u64>,
    /// The evaluation order, or the preference.
    order: Option<EvaluationOrderArg>,
    /// Reply without appending an entry to the session.
    transient: bool,
}

impl CallOptions {
    /// The per-call options of an engine tool without an `evaluation_order` argument: the
    /// time limit and the `transient` flag.
    fn of(time_limit_ms: Option<u64>, transient: Option<bool>) -> Self {
        Self {
            time_limit_ms,
            order: None,
            transient: transient.unwrap_or(false),
        }
    }
}

/// The tool arguments of a `tools/call`: the request's `arguments` object deserialized into
/// `P`, carrying `P`'s JSON schema (the newtype is transparent). A malformed argument — an
/// unknown `format` value, a missing field — is answered as a JSON-RPC invalid-params error,
/// so the tool never runs.
struct Parameters<P>(P);

impl<P: JsonSchema> JsonSchema for Parameters<P> {
    fn schema_name() -> Cow<'static, str> {
        P::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        P::json_schema(generator)
    }
}

impl<'a, S, P> FromContextPart<ToolCallContext<'a, S>> for Parameters<P>
where
    P: DeserializeOwned,
{
    fn from_context_part(context: &mut ToolCallContext<'a, S>) -> Result<Self, ErrorData> {
        let arguments = context.arguments.take().unwrap_or_default();
        serde_json::from_value(serde_json::Value::Object(arguments))
            .map(Parameters)
            .map_err(|err| ErrorData::invalid_params(format!("invalid arguments: {err}"), None))
    }
}

/// The arguments of the `simplify` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SimplifyArgs {
    /// The expression to simplify, in the session's input syntax (`#n` is entry n).
    expr: InputText,
    /// The evaluation order for this call: `whole` or `innermost_first` (the preference by default).
    #[serde(default)]
    evaluation_order: Option<EvaluationOrderArg>,
    /// The Trigonometry option: `auto` (the default), `expand` (expands `sin(x+y)`, `sin(2x)`, `tan(x+y)` into sines and cosines) or `collect` (combines products and powers of sines and cosines into sums of angles).
    #[serde(default)]
    trig: TrigArg,
    /// The Logarithm option: `auto` (the default), `expand` (splits `ln(a*b)` into `ln(a) + ln(b)` when a and b are declared positive) or `collect` (combines logarithms).
    #[serde(default)]
    log: LogArg,
    /// The Branch option of the final simplify.
    #[serde(default)]
    #[schemars(description = BRANCH_ARG_DESCRIPTION)]
    branch: BranchArg,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `expand` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ExpandArgs {
    /// The expression to expand.
    expr: InputText,
    /// The variables to expand with respect to; empty means all.
    #[serde(default)]
    vars: Option<Vec<String>>,
    /// The evaluation order for this call: `whole` or `innermost_first` (the preference by default).
    #[serde(default)]
    evaluation_order: Option<EvaluationOrderArg>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `factor` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct FactorArgs {
    /// The expression to factor.
    expr: InputText,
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
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `approximate` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ApproximateArgs {
    /// The expression to approximate.
    expr: InputText,
    /// The number of significant digits (the session's `digits` setting when set, else 10).
    #[serde(default)]
    digits: Option<u32>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `solve` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SolveArgs {
    /// The equation or system to solve (`expr` alone means `expr = 0`); an equality of
    /// equal-length vectors `v = w` solves element by element as a system.
    expr: InputText,
    /// The unknowns; empty means the only free variable. A system with
    /// more variables than equations needs them named here, or the reply is an error that says so.
    #[serde(default)]
    vars: Option<Vec<String>>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `solve_general` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SolveGeneralArgs {
    /// The equation to solve (`expr` alone means `expr = 0`); one equation only — a system,
    /// an inequality and `≠` are refused (`solve` takes systems of inequalities).
    expr: InputText,
    /// The unknown; omitted means the only free variable.
    #[serde(default)]
    var: Option<String>,
    /// The lower limit of the closed interval to list the solutions in; give both limits or
    /// neither.
    #[serde(default)]
    lower: Option<InputText>,
    /// The upper limit of the closed interval to list the solutions in; give both limits or
    /// neither.
    #[serde(default)]
    upper: Option<InputText>,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `check` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct CheckArgs {
    /// The relation to decide.
    expr: InputText,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `derivative` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DerivativeArgs {
    /// The expression to differentiate, in the session's input syntax (`#n` is entry n).
    expr: InputText,
    /// The variable to differentiate with respect to.
    var: String,
    /// How many times to differentiate (1 by default).
    #[serde(default)]
    order: Option<u32>,
    /// The Branch option of the final simplify.
    #[serde(default)]
    #[schemars(description = BRANCH_ARG_DESCRIPTION)]
    branch: BranchArg,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `integrate` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct IntegrateArgs {
    /// The expression to integrate, in the session's input syntax (`#n` is entry n).
    expr: InputText,
    /// The variable to integrate with respect to.
    var: String,
    /// The lower bound of a definite integral; give both bounds or neither.
    #[serde(default)]
    lower: Option<InputText>,
    /// The upper bound of a definite integral; give both bounds or neither.
    #[serde(default)]
    upper: Option<InputText>,
    /// The Branch option of the final simplify.
    #[serde(default)]
    #[schemars(description = BRANCH_ARG_DESCRIPTION)]
    branch: BranchArg,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `sum` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SumArgs {
    /// The expression to sum, in the session's input syntax (`#n` is entry n).
    expr: InputText,
    /// The variable to sum over.
    var: String,
    /// The lower bound of the sum, in input syntax (`#n` is entry n).
    lower: InputText,
    /// The upper bound of the sum, in input syntax (`#n` is entry n).
    upper: InputText,
    /// The Branch option of the final simplify.
    #[serde(default)]
    #[schemars(description = BRANCH_ARG_DESCRIPTION)]
    branch: BranchArg,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `prod` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ProdArgs {
    /// The expression to multiply, in the session's input syntax (`#n` is entry n).
    expr: InputText,
    /// The variable to multiply over.
    var: String,
    /// The lower bound of the product, in input syntax (`#n` is entry n).
    lower: InputText,
    /// The upper bound of the product, in input syntax (`#n` is entry n).
    upper: InputText,
    /// The Branch option of the final simplify.
    #[serde(default)]
    #[schemars(description = BRANCH_ARG_DESCRIPTION)]
    branch: BranchArg,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `limit` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct LimitArgs {
    /// The expression whose limit to take, in the session's input syntax (`#n` is entry n).
    expr: InputText,
    /// The variable to take the limit in.
    var: String,
    /// The point to approach, in the session's input syntax.
    at: InputText,
    /// The side to approach from: `left` or `right` (two-sided by default).
    #[serde(default)]
    side: Option<String>,
    /// The Branch option of the final simplify.
    #[serde(default)]
    #[schemars(description = BRANCH_ARG_DESCRIPTION)]
    branch: BranchArg,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `taylor` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct TaylorArgs {
    /// The expression to expand, in the session's input syntax (`#n` is entry n).
    expr: InputText,
    /// The variable to expand in.
    var: String,
    /// The point to expand at, in the session's input syntax.
    at: InputText,
    /// The degree of the Taylor polynomial.
    degree: u32,
    /// The Branch option of the final simplify.
    #[serde(default)]
    #[schemars(description = BRANCH_ARG_DESCRIPTION)]
    branch: BranchArg,
    /// The job's time limit in milliseconds (60 000 by default).
    #[serde(default)]
    time_limit_ms: Option<u64>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// The reply format: `compact` (the default: the canonical text), `text` (adds the LaTeX block) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `substitute` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SubstituteArgs {
    /// The expression to substitute in.
    expr: InputText,
    /// The `[from, to]` pairs, substituted left to right.
    pairs: Vec<(InputText, InputText)>,
    /// Reply without appending an entry to the session (false by default).
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
}

/// The arguments of the `parse` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ParseArgs {
    /// The expression to parse, in the session's input syntax (`#n` is entry n).
    expr: InputText,
}

/// The arguments of the `plot` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct PlotArgs {
    /// The expressions to plot, in the session's input syntax (`#n` is entry n); at least one is required.
    #[serde(default)]
    exprs: Option<Vec<InputText>>,
    /// The left edge of the view, in data coordinates (-10 by default); the range must be
    /// finite with min < max.
    #[serde(default)]
    xmin: Option<f64>,
    /// The right edge of the view, in data coordinates (10 by default); the range must be
    /// finite with min < max.
    #[serde(default)]
    xmax: Option<f64>,
    /// The bottom edge of the view, in data coordinates (-10 by default); the range must be
    /// finite with min < max.
    #[serde(default)]
    ymin: Option<f64>,
    /// The top edge of the view, in data coordinates (10 by default); the range must be
    /// finite with min < max.
    #[serde(default)]
    ymax: Option<f64>,
    /// The picture's width in pixels, from 1 to 4096 (600 by default).
    #[serde(default)]
    width: Option<u32>,
    /// The picture's height in pixels, from 1 to 4096 (400 by default).
    #[serde(default)]
    height: Option<u32>,
    /// Add the curves without appending each expression as an authored entry (the curves'
    /// source stays `None`); false by default.
    #[serde(default)]
    #[schemars(with = "bool")]
    transient: Option<bool>,
    /// Write the requested view into the session's plot view, so a mirrored window pane shows
    /// the same region as the returned SVG; false by default.
    #[serde(default)]
    #[schemars(with = "bool")]
    set_view: Option<bool>,
    /// The lower bound of a parametric curve's parameter range, in input syntax (-pi by default);
    /// ignored for the other curve kinds.
    #[serde(default)]
    t_min: Option<InputText>,
    /// The upper bound of a parametric curve's parameter range, in input syntax (pi by default);
    /// ignored for the other curve kinds.
    #[serde(default)]
    t_max: Option<InputText>,
    /// Draw a parametric curve as this many dots, a whole number from
    /// 2 to 10000; ignored for the other curve kinds.
    #[serde(default)]
    points: Option<u32>,
    /// The reply format: `compact` (the default: the `curves` line only), `text` (adds the SVG picture) or `json` (adds a machine-readable `structuredContent` object).
    #[serde(default)]
    format: ReplyFormat,
}

/// The arguments of the `append` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct AppendArgs {
    /// The expression to append as a new session entry, in the session's input syntax.
    expr: InputText,
}

/// The arguments of the `entry` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct EntryArgs {
    /// The 1-based position of the entry to show (`#n`).
    n: u32,
}

/// The arguments of the `steps` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct StepsArgs {
    /// The 1-based position of the entry to show (`#n`).
    n: u32,
}

/// The arguments of the `entries` tool: none.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct EntriesArgs {}

/// The arguments of the `settings` tool: none.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SettingsArgs {}

/// The arguments of the `set_setting` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct SetSettingArgs {
    /// The setting's name: `input_mode`, `implicit_mul`, `domain`, `angle_unit`, `precision`,
    /// `digits`, `radix_in` or `radix_out`.
    name: String,
    /// The new value: `character`/`word`, `normal`/`tight`, `real`/`complex`,
    /// `radian`/`degree`, `exact`/`mixed`/`approximate`, for `digits` a whole number from 1 to
    /// 100 or `default`, for `radix_in`/`radix_out` a whole number from 2 to 36.
    value: String,
}

/// The arguments of the `define` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DefineArgs {
    /// The left side of the definition: a name (`a`) or a function head (`f(x, y)`).
    lhs: InputText,
    /// The right side: the value the name is defined as.
    rhs: InputText,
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
    /// An interval of exact bounds such as `(1, inf)`, `[0, 5)` or `(-inf, -1]`, with the
    /// domain real or integer; optional.
    #[serde(default)]
    interval: Option<String>,
}

/// The arguments of the `declare_function` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DeclareFunctionArgs {
    /// The function name.
    name: String,
    /// The parameter names.
    params: Vec<String>,
    /// The body of the definition, in input syntax.
    body: InputText,
}

/// The arguments of the `declare_vector` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DeclareVectorArgs {
    /// The vector name.
    name: String,
    /// The components, in input syntax.
    values: Vec<InputText>,
}

/// The arguments of the `declare_matrix` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct DeclareMatrixArgs {
    /// The matrix name.
    name: String,
    /// The rows, each a list of cells in input syntax; all rows must have equal length.
    rows: Vec<Vec<InputText>>,
}

/// The arguments of the `reset` tool: none.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ResetArgs {}

/// The arguments of the `library` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct LibraryArgs {
    /// The id of the topic to load, such as `triangles`; leave it out to list the topics.
    #[serde(default)]
    topic: Option<String>,
}

/// The arguments of the `undo` tool: none.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct UndoArgs {}

/// The arguments of the `redo` tool: none.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct RedoArgs {}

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

/// The arguments of the `screenshot` tool.
#[derive(Deserialize, JsonSchema)]
#[serde(crate = "rmcp::serde")]
#[schemars(crate = "rmcp::schemars")]
struct ScreenshotArgs {
    /// What to capture: `window` (the whole app window), `entries` (the entries pane) or
    /// `plot` (the plot pane).
    target: String,
}

/// The server's tools; [`AkinoServer::new`] builds the router from this impl.
#[tool_router(allow_empty, vis = "pub(crate)")]
impl AkinoServer {
    #[tool(
        description = "Simplify an expression with the engine; replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object). The `log` (`auto`, `expand` or `collect`) and `branch` (`principal`, `real` or `any`) arguments set the engine's Logarithm and Branch options."
    )]
    async fn simplify(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SimplifyArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_op(
            &context,
            args.expr.into_string(),
            McpOp::Simplify {
                options: SimplifyOptions {
                    trig: args.trig.into(),
                    log: args.log.into(),
                    branch: args.branch.into(),
                },
            },
            "simplify",
            CallOptions {
                order: args.evaluation_order,
                ..CallOptions::of(args.time_limit_ms, args.transient)
            },
            args.format,
        )
        .await
    }

    #[tool(
        description = "Expand an expression, optionally with respect to the given variables; replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object). Trigonometric expansion is `simplify` with `trig: expand`."
    )]
    async fn expand(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<ExpandArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Expand {
            vars: args.vars.unwrap_or_default(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "expand",
            CallOptions {
                order: args.evaluation_order,
                ..CallOptions::of(args.time_limit_ms, args.transient)
            },
            args.format,
        )
        .await
    }

    #[tool(
        description = "Factor an expression; `amount` is trivial, squarefree, rational (the default), radical or complex. Replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object)."
    )]
    async fn factor(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<FactorArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Factor {
            amount: args.amount,
            vars: args.vars.unwrap_or_default(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "factor",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = "Approximate an expression to a number of significant digits (`digits` defaults to the session's `digits` setting when set, else 10); replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object)."
    )]
    async fn approximate(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<ApproximateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Approximate {
            digits: args.digits,
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "approximate",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = "Solve an equation or system for the given variables — an equality of equal-length vectors `v = w` solves element by element, and a linear system with symbolic coefficients or parameters answers the generic solution: `[a*x + b*y = c, d*x + h*y = f]` with vars `[\"x\",\"y\"]` gives `[x = (c*h - b*f)/(a*h - b*d), y = (a*f - c*d)/(a*h - b*d)]` (`e` is Euler's number; use another letter for a coefficient). A dependent system or an identity names its free unknowns with arbitrary constants `@1`, `@2`, … in `vars` order — `[x + y = 27, 2*x + 2*y = 54]` gives `[x = @1, y = 27 - @1]`; an inconsistent system answers `No solutions found`. An inequality in one unknown (`<`, `<=`, `>`, `>=`) answers one result per piece of its solution set, ascending — `x^2 > 4` gives `x < -2` and `x > 2`, a bounded piece is one chained relation (`abs(x) < 3` gives `-3 < x < 3`), no value gives `No solutions found`, every value `x = @1`, and an inequality the engine cannot solve (`sin(x) > 1/2`) comes back as typed; a symbolic coefficient of the unknown gives `x*sign(k) < 12/abs(k)`; A list of relations or a chain answers where all hold: in one unknown piece by piece, and a linear system in several unknowns with one result per corner point. `≠` is refused. Replies one result per solution as canonical text — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object). The same call also works inside an expression as `solve(eq, x)`."
    )]
    async fn solve(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SolveArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Solve {
            vars: args.vars.unwrap_or_default(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "solve",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = "Solve one equation for every solution. A periodic equation answers its solution families in an integer parameter `@n1`: `sin(x) = 1/2` gives `x = 2*pi*@n1 + pi/6` and `x = 2*pi*@n1 + 5*pi/6`, and `sin(x) = 0` gives `x = pi*@n1`. With `lower` and `upper` (give both or neither) it lists instead the solutions in that closed interval, ascending, without a parameter: `sin(x) = 1/2` from `0` to `2*pi` gives `x = pi/6` and `x = 5*pi/6`. An equation that is not periodic answers what `solve` answers. When no family is found, the principal solutions come with a `warning:` line. Solutions are real unless the session's domain is complex; an interval always lists real ones. A system, an inequality and `≠` are refused. In degree mode the angles are degrees: `x = 360*@n1 + 30`. Replies one result per family or solution as canonical text — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object)."
    )]
    async fn solve_general(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SolveGeneralArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        // Both limits or neither: the backend rejects one limit alone.
        let op = McpOp::SolveGeneral {
            var: args.var,
            lower: args.lower.map(InputText::into_string),
            upper: args.upper.map(InputText::into_string),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "solve_general",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = "Decide whether a relation holds; replies the verdict with its reason as canonical text — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object)."
    )]
    async fn check(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run_op(
            &context,
            args.expr.into_string(),
            McpOp::Check,
            "check",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = format!("Differentiate an expression with respect to a variable, `order` times (1 by default); replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object).{BRANCH_ARG_SENTENCE}")
    )]
    async fn derivative(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<DerivativeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Diff {
            var: args.var,
            order: args.order.unwrap_or(1),
            branch: args.branch.into(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "derivative",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = format!("Integrate an expression with respect to a variable, definite when both `lower` and `upper` are given; replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object).{BRANCH_ARG_SENTENCE} The answer may be a `piecewise` for a parameter with a special case; a definite integral with symbolic bounds the engine cannot decide is answered as F(b) - F(a) with a last reply line `warning: …`, and `declare` of the symbols (for example positive) gives the checked answer.")
    )]
    async fn integrate(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<IntegrateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        // Both bounds or neither: the backend rejects one bound alone.
        let op = McpOp::Integrate {
            var: args.var,
            lower: args.lower.map(InputText::into_string),
            upper: args.upper.map(InputText::into_string),
            branch: args.branch.into(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "integrate",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = format!("Sum an expression over a variable from lower to upper (both bounds required, in input syntax with #n); replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object).{BRANCH_ARG_SENTENCE} The answer may be a `piecewise` for a parameter with a special case.")
    )]
    async fn sum(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SumArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Sum {
            var: args.var,
            lower: Some(args.lower.into_string()),
            upper: Some(args.upper.into_string()),
            branch: args.branch.into(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "sum",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = format!("Multiply an expression over a variable from lower to upper (both bounds required, in input syntax with #n); replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object).{BRANCH_ARG_SENTENCE}")
    )]
    async fn prod(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<ProdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Product {
            var: args.var,
            lower: Some(args.lower.into_string()),
            upper: Some(args.upper.into_string()),
            branch: args.branch.into(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "prod",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = format!("Take the limit of an expression in a variable at a point, one-sided when `side` is `left` or `right`; replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object).{BRANCH_ARG_SENTENCE}")
    )]
    async fn limit(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<LimitArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        // The side goes through as given; the backend validates `left`/`right`.
        let op = McpOp::Limit {
            var: args.var,
            at: args.at.into_string(),
            side: args.side,
            branch: args.branch.into(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "limit",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = format!("Expand an expression as a Taylor polynomial in a variable at a point to a degree; replies the canonical text of the result — `format` `compact` (the default), `text` (adds the LaTeX block) or `json` (adds a `structuredContent` object).{BRANCH_ARG_SENTENCE}")
    )]
    async fn taylor(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<TaylorArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let op = McpOp::Taylor {
            var: args.var,
            at: args.at.into_string(),
            degree: args.degree,
            branch: args.branch.into(),
        };
        self.run_op(
            &context,
            args.expr.into_string(),
            op,
            "taylor",
            CallOptions::of(args.time_limit_ms, args.transient),
            args.format,
        )
        .await
    }

    #[tool(
        description = "Substitute [from, to] pairs in an expression, in the expression tree itself (no engine job, and nothing is evaluated: `simplify` the result for a value). The result lands as a new entry and the reply is its `#n` line; with `transient` no entry is added and the reply is the result's canonical text."
    )]
    async fn substitute(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SubstituteArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "substitute",
            McpRequestKind::Substitute {
                expr: args.expr.into_string(),
                pairs: args
                    .pairs
                    .into_iter()
                    .map(|(from, to)| (from.into_string(), to.into_string()))
                    .collect(),
                transient: args.transient.unwrap_or(false),
            },
        )
        .await
    }

    #[tool(
        description = "Parse an expression and reply with its canonical text, LaTeX and MathML forms without adding a session entry or running an engine job; a parse error is a tool error."
    )]
    async fn parse(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<ParseArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(parse_reply(
            self.dispatch_tool(
                &context,
                "parse",
                McpRequestKind::Parse {
                    expr: args.expr.into_string(),
                },
            )
            .await?,
        ))
    }

    #[tool(
        description = "Plot the given expressions over the view: sample each with acas-plot, add each as a curve of the session's plot (so a mirrored window shows them) and reply the curves' line (its curve numbers count curves, not entries) — `format` `compact` (the default), `text` (adds the one SVG picture with all the curves) or `json` (adds a `structuredContent` object with the curves, the expressions and the SVG). One expression may give several curves — a `vector(..)` family or any list of three or more expressions is one curve per element; a 2-element list in one variable is a parametric curve over `t_min..t_max` (default -pi..pi); a numeric pair or a list of pairs is drawn as dots; `points` draws a parametric curve as that many dots. A `piecewise(…)` is drawn case by case (its other symbols must be defined) and the line is cut where the curve jumps. `transient` adds the curves without appending entries and `set_view` also writes the requested view into the session's plot view; no engine job runs."
    )]
    async fn plot(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<PlotArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let PlotArgs {
            exprs,
            xmin,
            xmax,
            ymin,
            ymax,
            width,
            height,
            transient,
            set_view,
            t_min,
            t_max,
            points,
            format,
        } = args;
        // An empty or missing list is refused here, before anything is dispatched.
        let Some(exprs) = exprs.filter(|exprs| !exprs.is_empty()) else {
            return Ok(tool_error("give at least one expression in exprs"));
        };
        let exprs = texts(exprs);
        let transient = transient.unwrap_or(false);
        let set_view = set_view.unwrap_or(false);
        let reply = self
            .dispatch_tool(
                &context,
                "plot",
                McpRequestKind::PlotAdd {
                    exprs: exprs.clone(),
                    xmin,
                    xmax,
                    ymin,
                    ymax,
                    width,
                    height,
                    transient,
                    set_view,
                    t_min: t_min.map(InputText::into_string),
                    t_max: t_max.map(InputText::into_string),
                    points,
                },
            )
            .await?;
        Ok(plot_reply(reply, &exprs, format, transient))
    }

    #[tool(
        description = "Append an expression as a new session entry and return its `#n` line; a parse error is a tool error and adds nothing. A text that starts with `\"` appends a comment instead (`**bold**`, `*italic*`, `# ` sizes, `->centered<-`, `#n` links)."
    )]
    async fn append(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<AppendArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "append",
            McpRequestKind::Append {
                text: args.expr.into_string(),
            },
        )
        .await
    }

    #[tool(
        description = "Show the session entry at the 1-based position `n` (its `#n` line); an unknown position is a tool error."
    )]
    async fn entry(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<EntryArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "entry",
            McpRequestKind::Entry { n: args.n as usize },
        )
        .await
    }

    #[tool(
        description = "Show how session entry `#n` was obtained: its `#n` line and a `from: <tool>(#k, …)` line naming the command and the source entries it used, or `from: typed` for a typed entry; an unknown position is a tool error."
    )]
    async fn steps(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<StepsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "steps",
            McpRequestKind::Steps { n: args.n as usize },
        )
        .await
    }

    #[tool(
        description = "List every session entry in order, one `#n` line each; an empty session is an empty list."
    )]
    async fn entries(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(_args): Parameters<EntriesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(&context, "entries", McpRequestKind::Entries)
            .await
    }

    #[tool(
        description = "List the session's settings — input_mode, implicit_mul, domain, angle_unit, precision, digits, radix_in, radix_out and assumptions — one name = value line each. radix_in is the base typed numbers are read in, radix_out the base results are shown in."
    )]
    async fn settings(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(_args): Parameters<SettingsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(&context, "settings", McpRequestKind::Settings)
            .await
    }

    #[tool(
        description = "Set one session setting: name is one of input_mode, implicit_mul, domain, angle_unit, precision, digits, radix_in, radix_out and value its new value (character|word, normal|tight, real|complex, radian|degree, exact|mixed|approximate, for digits a whole number from 1 to 100 or `default`, for radix_in/radix_out a whole number from 2 to 36); replies with the changed name = value line only. The change affects all later parsing and evaluation, is one undo step, and is saved with the session; an unknown name or value is a tool error. radix_in is the base typed numbers are read in, and radix_out the base results are shown in: with an output base other than 10, engine replies keep their base-10 canonical text and add one `base N:` line per result."
    )]
    async fn set_setting(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetSettingArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "set_setting",
            McpRequestKind::SetSetting {
                name: args.name,
                value: args.value,
            },
        )
        .await
    }

    #[tool(
        description = "Define `lhs := rhs` as a new session entry, so later expressions can use the name; returns the entry's `#n` line."
    )]
    async fn define(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<DefineArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "define",
            McpRequestKind::Define {
                lhs: args.lhs.into_string(),
                rhs: args.rhs.into_string(),
            },
        )
        .await
    }

    #[tool(
        description = "Declare a name's domain — real, complex, integer, positive, nonnegative, negative or nonpositive — as a session entry, so the engine assumes it; with the domain real or integer, the optional `interval` of exact bounds such as `(1, inf)` declares a range (`b :∈ Real (1, inf)`), which lets integrals such as `int(1/x^b, x, 1, inf)` answer; `solve` leaves out the solutions outside the declaration; declaring a name again replaces its declaration for every later call; returns the entry's `#n` line."
    )]
    async fn declare(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<DeclareArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let kind = match args.interval {
            Some(interval) => McpRequestKind::DeclareInterval {
                name: args.name,
                domain: args.domain,
                interval,
            },
            None => McpRequestKind::Declare {
                name: args.name,
                domain: args.domain,
            },
        };
        self.call_text(&context, "declare", kind).await
    }

    #[tool(
        description = "Declare a function `name(params…) := body` as a session entry, registering the name as a function of that arity, so `name(…)` calls parse; returns the entry's `#n` line."
    )]
    async fn declare_function(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<DeclareFunctionArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "declare_function",
            McpRequestKind::DeclareFunction {
                name: args.name,
                params: args.params,
                body: args.body.into_string(),
            },
        )
        .await
    }

    #[tool(
        description = "Declare a vector `name := [values…]` as a session entry; returns the entry's `#n` line."
    )]
    async fn declare_vector(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<DeclareVectorArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "declare_vector",
            McpRequestKind::DeclareVector {
                name: args.name,
                values: texts(args.values),
            },
        )
        .await
    }

    #[tool(
        description = "Declare a matrix `name := [[…], …]` as a session entry, rows of equal length; returns the entry's `#n` line."
    )]
    async fn declare_matrix(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<DeclareMatrixArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(
            &context,
            "declare_matrix",
            McpRequestKind::DeclareMatrix {
                name: args.name,
                rows: args.rows.into_iter().map(texts).collect(),
            },
        )
        .await
    }

    #[tool(
        description = "Reset the session to empty: every entry, definition and declaration is gone."
    )]
    async fn reset(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(_args): Parameters<ResetArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(&context, "reset", McpRequestKind::Reset)
            .await
    }

    #[tool(
        description = "Undo the last session change and return the new entries list; when there is nothing to undo the reply is \"nothing to undo\"."
    )]
    async fn undo(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(_args): Parameters<UndoArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(&context, "undo", McpRequestKind::Undo).await
    }

    #[tool(
        description = "Ready-made, tested definitions by topic (geometry, calculus, differential equations, vectors, statistics, physics, finance and more). Without `topic`: one line per topic with its id and the names it defines; nothing is loaded. With a topic's id: appends its definitions to the session as ordinary entries, one undo step, and replies one `#n: signature — meaning` line per definition added, then the names already there. A name that the session defines differently adds nothing and is an error. Load a topic rather than writing these formulas yourself. `plot` runs no engine job, so `simplify` a library call first and plot the result."
    )]
    async fn library(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<LibraryArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let kind = McpRequestKind::Library { topic: args.topic };
        self.call_text(&context, "library", kind).await
    }

    #[tool(
        description = "Redo the last undone session change and return the new entries list; when there is nothing to redo the reply is \"nothing to redo\"."
    )]
    async fn redo(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(_args): Parameters<RedoArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_text(&context, "redo", McpRequestKind::Redo).await
    }

    #[tool(
        description = "Save the session to a `*.acas` file under the server's working directory; any other path is refused. Returns the entry count and the path."
    )]
    async fn save(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<SaveArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_file(&context, "save", &args.path, true).await
    }

    #[tool(
        description = "Load a `*.acas` session file under the server's working directory as the new session; any other path is refused. Returns the entry count and the path."
    )]
    async fn open(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<OpenArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        self.call_file(&context, "open", &args.path, false).await
    }

    #[tool(
        description = "Capture a picture of the window, the entries pane or the plot pane as a PNG image (headless: only \"plot\" works, rasterized from the session's curves)."
    )]
    async fn screenshot(
        &self,
        context: RequestContext<RoleServer>,
        Parameters(args): Parameters<ScreenshotArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(screenshot_reply(
            self.dispatch_tool(
                &context,
                "screenshot",
                McpRequestKind::Screenshot {
                    target: args.target,
                },
            )
            .await?,
        ))
    }
}

impl AkinoServer {
    /// Sends `kind` through the server's backend and waits for the reply. Headless, the request
    /// is applied in-process on a blocking thread (the state lock is held for the whole call, so
    /// tool calls serialize), with the job's cancel token wired to `notifications/cancelled`;
    /// when the call changed the entries document, subscribed clients get a
    /// `notifications/resources/updated` for the entries resource, sent once rmcp has written
    /// the reply so the notification follows it. Windowed, the request goes out on the channel to
    /// the app, which answers on the reply channel — and a cancellation sends a `CancelRun`
    /// after it, so the app stops the pending job. A channel failure is a protocol error.
    async fn dispatch(
        &self,
        context: &RequestContext<RoleServer>,
        kind: McpRequestKind,
    ) -> Result<McpReply, ErrorData> {
        match self.backend.clone() {
            Backend::Headless(headless) => {
                // A cancelled request gets no reply (rmcp drops it), but the job must still
                // stop, so the request's cancellation token cancels the engine job from a
                // detached task.
                let cancel = CancelToken::new();
                let cancel_on_notify = cancel.clone();
                let ct = context.ct.clone();
                tokio::spawn(async move {
                    ct.cancelled().await;
                    cancel_on_notify.cancel();
                });
                // The backend is synchronous, so the request runs on a blocking thread; its
                // entries-change flag tells whether subscribed clients can be notified.
                let caller = headless.clone();
                let (reply, changed) =
                    match tokio::task::spawn_blocking(move || caller.call(kind, &cancel)).await {
                        Ok(result) => result,
                        Err(err) => (
                            McpReply::Text(Err(format!("the request did not finish: {err}"))),
                            false,
                        ),
                    };
                if changed {
                    // rmcp cancels the request's token once it has sent the reply, so the
                    // update notification goes out after the reply, not before it.
                    let server = self.clone();
                    let peer = context.peer.clone();
                    let ct = context.ct.clone();
                    tokio::spawn(async move {
                        ct.cancelled().await;
                        server.notify_entries_changed(&peer).await;
                    });
                }
                Ok(reply)
            }
            Backend::Windowed(sender) => {
                let (tx, rx) = std::sync::mpsc::channel();
                // On cancellation the app gets a CancelRun after the request, so its pending
                // job stops; the dummy reply channel is never read. rmcp also cancels the
                // token once the reply has been sent, so a cancellation that arrives only
                // after the reply is not forwarded — the request is done by then.
                let replied = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let watcher_replied = Arc::clone(&replied);
                let cancel_sender = sender.clone();
                let ct = context.ct.clone();
                tokio::spawn(async move {
                    ct.cancelled().await;
                    if !watcher_replied.load(std::sync::atomic::Ordering::SeqCst) {
                        let (dummy_tx, _dummy_rx) = std::sync::mpsc::channel();
                        let _ = cancel_sender.send(McpRequest {
                            kind: McpRequestKind::CancelRun,
                            reply: ReplyTx(Arc::new(dummy_tx)),
                        });
                    }
                });
                sender
                    .send(McpRequest {
                        kind,
                        reply: ReplyTx(Arc::new(tx)),
                    })
                    .map_err(|_| {
                        ErrorData::internal_error("the app's request channel is closed", None)
                    })?;
                let reply = tokio::task::spawn_blocking(move || rx.recv()).await;
                replied.store(true, std::sync::atomic::Ordering::SeqCst);
                match reply {
                    Ok(Ok(reply)) => Ok(reply),
                    Ok(Err(_)) => Err(ErrorData::internal_error(
                        "the app dropped the request before answering",
                        None,
                    )),
                    Err(err) => Err(ErrorData::internal_error(
                        format!("the reply did not arrive: {err}"),
                        None,
                    )),
                }
            }
        }
    }

    /// Dispatches an engine tool's `RunOp` request: `expr` with `op` under the tool's
    /// `command` name and the per-call `call` options (time limit default
    /// [`DEFAULT_TIME_LIMIT_MS`], evaluation order default the preference), and maps the reply
    /// as an engine tool's — the text blocks follow `format` and with `json` the reply also
    /// carries a `structuredContent` object: see [`engine_reply`].
    async fn run_op(
        &self,
        context: &RequestContext<RoleServer>,
        expr: String,
        op: McpOp,
        command: &'static str,
        call: CallOptions,
        format: ReplyFormat,
    ) -> Result<CallToolResult, ErrorData> {
        let kind = McpRequestKind::RunOp {
            expr,
            op,
            command: command.to_owned(),
            time_limit_ms: call.time_limit_ms.unwrap_or(DEFAULT_TIME_LIMIT_MS),
            order: call.order.map(EvalOrder::from),
            transient: call.transient,
        };
        Ok(engine_reply(
            self.dispatch_tool(context, command, kind).await?,
            format,
        ))
    }

    /// The entries list as its `#n: …` lines: dispatches an `EntriesLines` request through
    /// the backend — the `acas://entries` resource's JSON array items. Any other reply is a
    /// protocol error.
    pub(crate) async fn entries_lines(
        &self,
        context: &RequestContext<RoleServer>,
    ) -> Result<Vec<String>, ErrorData> {
        match self.dispatch(context, McpRequestKind::EntriesLines).await? {
            McpReply::Lines(lines) => Ok(lines),
            other => Err(ErrorData::internal_error(
                format!(
                    "the entries request did not answer with lines: {}",
                    reply_kind(&other)
                ),
                None,
            )),
        }
    }

    /// Dispatches `kind` and maps the reply as a session tool's (a text reply): see
    /// [`text_reply`].
    async fn call_text(
        &self,
        context: &RequestContext<RoleServer>,
        tool: &str,
        kind: McpRequestKind,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(text_reply(self.dispatch_tool(context, tool, kind).await?))
    }

    /// Dispatches a `Save` (`save` is true) or `Open` request for the path: the path policy
    /// stays here — the backend writes whatever path it is given — so `raw` goes through
    /// [`session_path`] first and its tool error is the answer when the path is refused.
    async fn call_file(
        &self,
        context: &RequestContext<RoleServer>,
        tool: &str,
        raw: &str,
        save: bool,
    ) -> Result<CallToolResult, ErrorData> {
        let path = match session_path(raw) {
            Ok(path) => path,
            Err(result) => return Ok(result),
        };
        let path = path.to_string_lossy().into_owned();
        let kind = if save {
            McpRequestKind::Save { path }
        } else {
            McpRequestKind::Open { path }
        };
        self.call_text(context, tool, kind).await
    }

    /// Dispatches one tool call named `tool` through [`AkinoServer::dispatch`] — the single
    /// place every `tools/call` passes through — and logs the call with its duration.
    async fn dispatch_tool(
        &self,
        context: &RequestContext<RoleServer>,
        tool: &str,
        kind: McpRequestKind,
    ) -> Result<McpReply, ErrorData> {
        let start = Instant::now();
        let result = self.dispatch(context, kind).await;
        debug!(tool = %tool, elapsed_ms = start.elapsed().as_millis() as u64, "tool call");
        result
    }
}

/// A successful tool result: `blocks` as the content, `structured` as the optional
/// `structuredContent`.
fn success_result(blocks: Vec<ContentBlock>, structured: Option<Value>) -> CallToolResult {
    let mut result = CallToolResult::success(blocks);
    result.structured_content = structured;
    result
}

/// The text blocks of a `format` reply: the `text` format also carries `second` as a second
/// block, the other formats only `first`.
fn text_blocks(format: ReplyFormat, first: String, second: Option<String>) -> Vec<ContentBlock> {
    match (format, second) {
        (ReplyFormat::Text, Some(second)) => {
            vec![ContentBlock::text(first), ContentBlock::text(second)]
        }
        _ => vec![ContentBlock::text(first)],
    }
}

/// An engine tool's reply: `Engine(Ok)` is the one-block success (the canonical text, carrying
/// the note and the `warning: …` line when the answer has them, plus one `base N: …` line per
/// result when the session's output base is not 10) with
/// `format` `compact` (the default) or `json` — `json` also carries the `structuredContent`
/// object of [`engine_structured`] — and the two-block success (canonical text, then LaTeX in
/// the output base) with `format` `text`; `Engine(Err)` and `Text(Err)` are tool errors (the
/// backend answers
/// parse and settings errors of a `RunOp` as `Text(Err)`), `Text(Ok)` is a one-block success,
/// and any other reply is a tool error naming its kind.
fn engine_reply(reply: McpReply, format: ReplyFormat) -> CallToolResult {
    match reply {
        McpReply::Engine {
            response: Ok(output),
            entry,
            style,
        } => {
            let note = output.note.as_deref();
            let warning = output.warning.as_deref();
            // Each result's text is printed once: the base-10 canonical texts serve the text
            // block and the `json` reply's `canonical` field, the output-base texts the
            // `base N: …` lines and the `radix` object.
            let base_ten = joined(&output.results, print_canonical);
            // Base 10 writes the results as they are, so it gets no base line.
            let in_base: Vec<String> = if style.radix != RADIX_TEN {
                output
                    .results
                    .iter()
                    .map(|result| print_canonical_in(result, &style))
                    .collect()
            } else {
                Vec::new()
            };
            let canonical = canonical_text(&base_ten, &in_base, &style, note, warning);
            // The LaTeX form is a reply block in the `text` format and part of the `json`
            // format's `structuredContent`; `compact` never prints it. Both write the results in
            // the session's output base.
            let latex =
                (format != ReplyFormat::Compact).then(|| latex_text(&output.results, &style));
            let structured = match (&latex, format) {
                (Some(latex), ReplyFormat::Json) => Some(engine_structured(
                    &output,
                    entry,
                    &plain_text(&base_ten, note, warning),
                    latex,
                    &style,
                    (!in_base.is_empty()).then(|| in_base.join("\n")),
                )),
                _ => None,
            };
            success_result(text_blocks(format, canonical, latex), structured)
        }
        McpReply::Engine {
            response: Err(err), ..
        } => tool_error(err.to_string()),
        McpReply::Text(Ok(text)) => CallToolResult::success(vec![ContentBlock::text(text)]),
        McpReply::Text(Err(err)) => tool_error(err),
        other => tool_error(format!(
            "{} does not answer an engine tool",
            reply_kind(&other)
        )),
    }
}

/// A session tool's reply: a `Text` success or error; any other reply is a tool error naming its
/// kind.
fn text_reply(reply: McpReply) -> CallToolResult {
    match reply {
        McpReply::Text(Ok(text)) => CallToolResult::success(vec![ContentBlock::text(text)]),
        McpReply::Text(Err(err)) => tool_error(err),
        other => tool_error(format!(
            "{} does not answer a session tool",
            reply_kind(&other)
        )),
    }
}

/// The `plot` tool's reply: with `format` `compact` (the default) or `json`, the one text block
/// is the curves' line — `json` also carries the `structuredContent` object (the curves, the
/// expressions and the SVG, always as arrays) — and with `format` `text` the reply is the two
/// blocks, the curves' line and their one SVG picture; the tool error is any failure reply.
/// Any other reply variant does not fit. A `transient` plot added its curves without entries,
/// so its line is a `transient plot: …` naming the expressions and its `curves` array is empty.
fn plot_reply(
    reply: McpReply,
    labels: &[String],
    format: ReplyFormat,
    transient: bool,
) -> CallToolResult {
    match reply {
        McpReply::Plot(Ok((curves, svg))) => {
            // A transient plot's curves point at no entry, so the reply names no `#n` tags.
            let exprs = labels.join(", ");
            let tags = if transient {
                Vec::new()
            } else {
                curves.iter().map(|n| format!("#{n}")).collect::<Vec<_>>()
            };
            let line = if transient {
                format!("transient plot: {exprs}")
            } else {
                let noun = if curves.len() == 1 { "curve" } else { "curves" };
                format!("{noun} {}: {exprs}", tags.join(", "))
            };
            let structured = (format == ReplyFormat::Json).then(|| {
                json!({
                    "curves": tags,
                    "exprs": labels,
                    "svg": &svg,
                })
            });
            // The SVG is a reply block only in the `text` format; `json` carries it in the
            // `structuredContent` and `compact` does not send it at all.
            success_result(
                text_blocks(format, line, (format == ReplyFormat::Text).then_some(svg)),
                structured,
            )
        }
        McpReply::Plot(Err(err)) | McpReply::Text(Err(err)) => tool_error(err),
        McpReply::Text(Ok(_))
        | McpReply::Engine { .. }
        | McpReply::Parse(_)
        | McpReply::Lines(_)
        | McpReply::Image(_) => tool_error("the reply is not a plot result"),
    }
}

/// The `parse` tool's reply: the canonical text, the LaTeX form and the MathML form as three
/// text blocks, or the tool error; any other reply variant does not fit.
fn parse_reply(reply: McpReply) -> CallToolResult {
    match reply {
        McpReply::Parse(Ok(forms)) => CallToolResult::success(vec![
            ContentBlock::text(forms.canonical),
            ContentBlock::text(forms.latex),
            ContentBlock::text(forms.mathml),
        ]),
        McpReply::Parse(Err(err)) | McpReply::Text(Err(err)) => tool_error(err),
        McpReply::Text(Ok(_))
        | McpReply::Engine { .. }
        | McpReply::Plot(_)
        | McpReply::Lines(_)
        | McpReply::Image(_) => tool_error("the reply is not a parse result"),
    }
}

/// The `screenshot` tool's reply: an `Image` success is the one image content block (the PNG
/// bytes, base64-encoded, as `image/png`); a `Text` error is the tool error, and any other reply
/// is a tool error naming its kind.
fn screenshot_reply(reply: McpReply) -> CallToolResult {
    match reply {
        McpReply::Image(bytes) => CallToolResult::success(vec![ContentBlock::image(
            STANDARD.encode(bytes),
            "image/png",
        )]),
        McpReply::Text(Err(err)) => tool_error(err),
        other => tool_error(format!(
            "{} does not answer the screenshot tool",
            reply_kind(&other)
        )),
    }
}

/// The results' forms printed with `print`, joined by newlines.
fn joined(results: &[Expr], print: impl Fn(&Expr) -> String) -> String {
    let mut text = String::new();
    for (i, result) in results.iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        text.push_str(&print(result));
    }
    text
}

/// The canonical text block of an engine reply: `base_ten`, the results' base-10 canonical
/// texts joined by newlines, then — when the session's output base is not 10 — one
/// `base N: …` line per result with the result's `in_base` text, then the note on its own
/// line when there is one, and the warning as a `warning: …` line after the results (and after
/// the note line when there is one).
fn canonical_text(
    base_ten: &str,
    in_base: &[String],
    style: &NumberStyle,
    note: Option<&str>,
    warning: Option<&str>,
) -> String {
    let mut text = base_ten.to_owned();
    for text_in_base in in_base {
        push_line(&mut text, &format!("base {}: {text_in_base}", style.radix));
    }
    append_note_warning(&mut text, note, warning);
    text
}

/// The `json` reply's `canonical` field: `base_ten` with the note and the warning lines —
/// it never carries a base line.
fn plain_text(base_ten: &str, note: Option<&str>, warning: Option<&str>) -> String {
    let mut text = base_ten.to_owned();
    append_note_warning(&mut text, note, warning);
    text
}

/// Appends the note on its own line when there is one, and the warning as a `warning: …` line
/// after it.
fn append_note_warning(text: &mut String, note: Option<&str>, warning: Option<&str>) {
    if let Some(note) = note {
        push_line(text, note);
    }
    if let Some(warning) = warning {
        push_line(text, &format!("warning: {warning}"));
    }
}

/// Appends `line` to `text` on its own line, unless `text` is empty.
fn push_line(text: &mut String, line: &str) {
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(line);
}

/// The LaTeX forms of the results in the base of `style`, joined by newlines.
fn latex_text(results: &[Expr], style: &NumberStyle) -> String {
    joined(results, |expr| print_latex_in(expr, style))
}

/// The `structuredContent` object of a `json`-format engine reply: the first result entry's
/// `#n` line (`null` when the results did not land as entries), the base-10 canonical text of
/// the reply (`canonical`, the `warning: …` line included), the LaTeX text in the output base
/// (`latex`), every result's MathML form in the output base joined by newlines, the note and
/// the warning (`null` when there is none of each), and — off base 10 — the `radix` object
/// `{"base": N, "text": …}` with the results' texts in the output base (`null` in base 10).
fn engine_structured(
    output: &EngineOutput,
    entry: Option<usize>,
    canonical: &str,
    latex: &str,
    style: &NumberStyle,
    radix_text: Option<String>,
) -> Value {
    // Base 10 carries no `radix` object.
    let radix = match radix_text {
        Some(text) => json!({
            "base": style.radix,
            "text": text,
        }),
        None => Value::Null,
    };
    json!({
        "entry": entry.map(|n| format!("#{n}")),
        "canonical": canonical,
        "latex": latex,
        "mathml": joined(&output.results, |expr| {
            print_mathml_in(expr, None, &MathTheme::default(), style)
        }),
        "note": output.note,
        "warning": output.warning,
        "radix": radix,
    })
}

/// A tool error result with one text block.
fn tool_error(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

/// The reply's kind as a noun phrase — `a text reply`, `a parse reply`, `an engine reply`,
/// `a plot reply`, `a lines reply`, `an image reply` — for the does-not-answer tool errors.
/// The exhaustive match keeps a new [`McpReply`] variant a compile error here.
fn reply_kind(reply: &McpReply) -> &'static str {
    match reply {
        McpReply::Text(_) => "a text reply",
        McpReply::Parse(_) => "a parse reply",
        McpReply::Engine { .. } => "an engine reply",
        McpReply::Plot(_) => "a plot reply",
        McpReply::Lines(_) => "a lines reply",
        McpReply::Image(_) => "an image reply",
    }
}

/// The server process's working directory in the two spellings the path checks compare against:
/// as `current_dir` reports it, which is what `std::path::absolute` joins a relative path onto,
/// and canonicalized, which is what a symlink-resolved path looks like (on Windows a verbatim
/// `\\?\C:\…` path, which never has the same prefix as the plain `C:\…` one). Computed once:
/// the process CWD never changes.
struct Cwd {
    /// The directory as `current_dir` spells it.
    lexical: PathBuf,
    /// The same directory with every link resolved.
    real: PathBuf,
}

static CWD: LazyLock<Result<Cwd, String>> = LazyLock::new(|| {
    let lexical = std::env::current_dir()
        .map_err(|err| format!("cannot read the working directory: {err}"))?;
    let real = std::fs::canonicalize(&lexical).unwrap_or_else(|_| lexical.clone());
    Ok(Cwd { lexical, real })
});

/// The `*.acas` path a `save`/`open` argument resolves to: the file must carry the `acas`
/// extension and stay under the server process's CWD — checked after lexical normalization
/// against the CWD, then again on the symlink-resolved path (a missing file resolves through
/// its parent directory) — so an absolute path elsewhere, a `..` escape, a non-`.acas` file or
/// a symbolic link leading out of the working directory is refused before any file is touched.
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
    let cwd = match CWD.as_ref() {
        Ok(cwd) => cwd,
        Err(message) => return Err(tool_error(message.clone())),
    };
    if !normalized.starts_with(&cwd.lexical) {
        return Err(tool_error(format!(
            "\"{path}\" is outside the working directory {}",
            cwd.lexical.display()
        )));
    }
    // A lexical prefix says nothing about symlinks: a link under the CWD can lead outside it,
    // so the path is resolved and both checks run again on the real location.
    let resolved = if normalized.symlink_metadata().is_ok() {
        // The path exists in some form — a dangling symlink included, and resolving that one
        // fails here.
        std::fs::canonicalize(&normalized)
            .map_err(|err| tool_error(format!("cannot resolve \"{path}\": {err}")))?
    } else {
        // `save` creates a missing file, so resolve the parent directory and reattach the
        // name; a missing parent cannot be created under the CWD, so its error is the answer.
        let parent = normalized
            .parent()
            .ok_or_else(|| tool_error(format!("cannot resolve \"{path}\"")))?;
        let name = normalized
            .file_name()
            .ok_or_else(|| tool_error(format!("cannot resolve \"{path}\"")))?;
        std::fs::canonicalize(parent)
            .map_err(|err| tool_error(format!("cannot resolve \"{path}\": {err}")))?
            .join(name)
    };
    if !resolved.starts_with(&cwd.real) {
        return Err(tool_error(format!(
            "\"{path}\" is outside the working directory {}",
            cwd.lexical.display()
        )));
    }
    // A `.acas` link can still name a target without the extension.
    if resolved.extension() != Some(OsStr::new("acas")) {
        return Err(tool_error(format!("\"{path}\" is not an .acas file")));
    }
    Ok(resolved)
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
