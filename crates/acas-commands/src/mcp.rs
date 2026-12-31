//! Requests from the MCP server (`akinocas --mcp` with a window): the app drains them as
//! [`Action::Mcp`](crate::Action::Mcp) each frame and answers on the request's reply channel, so
//! the whole path lives in egui-free `update()` and is unit-tested.

use acas_i18n::Lang;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc::Sender};

use acas_engine::{Branch, EngineOp, EngineResponse, FactorAmount, SimplifyOptions};
use acas_expr::build::{int, node, sym};
use acas_expr::lexer::{TokenKind, lex};
use acas_expr::names::{
    DECLARATION_DOMAINS, DECLARATION_INTERVALS, capitalize_first, constant_meaning,
    greek_letter_name, is_calculus_function, reserved_bound_variable, reserved_variable_message,
};
use acas_expr::parser::{Input, ParseContext, parse, parse_input};
use acas_expr::radix::RADIX_TEN;
use acas_expr::relation::is_relation_or_chain;
use acas_expr::{
    Expr, Head, MathTheme, Name, NumberStyle, ParseError, ParseErrorKind, build, print_canonical,
    print_canonical_in, print_latex, print_mathml, substitute,
};
use acas_plot::png::{DEFAULT_SIZE, render_png};
use acas_plot::svg::{SvgCurve, render};
use acas_plot::{
    Angle, CompiledCurve, CurveKind, CurveStyle, PALETTE, View, classify, param_range, plot_targets,
};
use acas_session::{
    Body, Curve, Entry, EntryId, MAX_DISCRETE, MIN_DISCRETE, PlotView, Provenance, Session,
    SessionSettings, comment_line, comment_typed,
};

use crate::build::as_reloaded;
use crate::declare_form::{NameError, checked_name_text, parse_declaration};
use crate::display::display_style;
use crate::files;
use crate::library::{self, Item, Library};
use crate::menu::Setting;
use crate::plot::{compile_session_curve, domain_of, drawable_range, parse_bound, with_domain};
use crate::prefs::{ANGLE_UNITS, DOMAINS, IMPLICIT_MULS, INPUT_MODES, PRECISIONS, name_of};
use crate::run::Scope;
use crate::settings::MCP_DEFAULT_DIGITS;
use crate::update::{
    BUSY_MESSAGE, join_messages, merge_built_warnings, parse_messages, parse_warning,
};
use crate::{AppState, Effect, Registry, plot_angle, run};

/// The reply channel of an [`McpRequest`]. The `Arc` keeps the request `Clone`; two requests are
/// equal when their [`McpRequestKind`]s are (see [`McpRequest`]'s `PartialEq`), regardless of the
/// channel.
#[derive(Clone, Debug)]
pub struct ReplyTx(pub Arc<Sender<McpReply>>);

/// The engine operation an MCP tool asks for, with its arguments in input syntax; `apply`
/// parses them with the session's context and builds the [`acas_engine::EngineOp`].
#[derive(Clone, Debug, PartialEq)]
pub enum McpOp {
    /// Simplify with these Trigonometry, Logarithm and Branch options.
    Simplify {
        /// The options.
        options: acas_engine::SimplifyOptions,
    },
    /// Expand in `vars` (empty means all).
    Expand {
        /// The variables, as names.
        vars: Vec<String>,
    },
    /// Factor with `amount` (`None` = rational) in `vars`.
    Factor {
        /// The amount label.
        amount: Option<String>,
        /// The variables, as names.
        vars: Vec<String>,
    },
    /// Approximate to `digits` significant digits; `None` falls back to the session's `digits`,
    /// then to [`MCP_DEFAULT_DIGITS`].
    Approximate {
        /// The number of digits, or `None` for the session's value then the MCP's default.
        digits: Option<u32>,
    },
    /// Solve in `vars` (empty means all).
    Solve {
        /// The variables, as names.
        vars: Vec<String>,
    },
    /// Solve one equation for every solution: a periodic equation answers its solution
    /// families in an integer parameter, any other equation what [`McpOp::Solve`] answers.
    /// With both limits, the solutions in that closed interval are listed instead.
    SolveGeneral {
        /// The unknown, as a name; `None` means the only free variable.
        var: Option<String>,
        /// The lower limit of the interval, in input syntax.
        lower: Option<String>,
        /// The upper limit of the interval, in input syntax.
        upper: Option<String>,
    },
    /// Check the relation.
    Check,
    /// The `order`-th derivative in `var`, simplified.
    Diff {
        /// The variable.
        var: String,
        /// The order.
        order: u32,
        /// The Branch option of the final Simplify.
        branch: acas_engine::Branch,
    },
    /// The integral in `var`, definite when both bounds are given, simplified.
    Integrate {
        /// The variable.
        var: String,
        /// The lower bound, in input syntax.
        lower: Option<String>,
        /// The upper bound, in input syntax.
        upper: Option<String>,
        /// The Branch option of the final Simplify.
        branch: acas_engine::Branch,
    },
    /// The sum of `expr` in `var` from `lower` to `upper`, simplified.
    Sum {
        /// The variable.
        var: String,
        /// The lower bound, in input syntax.
        lower: Option<String>,
        /// The upper bound, in input syntax.
        upper: Option<String>,
        /// The Branch option of the final Simplify.
        branch: acas_engine::Branch,
    },
    /// The product of `expr` in `var` from `lower` to `upper`, simplified.
    Product {
        /// The variable.
        var: String,
        /// The lower bound, in input syntax.
        lower: Option<String>,
        /// The upper bound, in input syntax.
        upper: Option<String>,
        /// The Branch option of the final Simplify.
        branch: acas_engine::Branch,
    },
    /// The limit in `var` at `at`, one-sided when `side` is `left`/`right`, simplified.
    Limit {
        /// The variable.
        var: String,
        /// The point, in input syntax.
        at: String,
        /// The side: `left` or `right`.
        side: Option<String>,
        /// The Branch option of the final Simplify.
        branch: acas_engine::Branch,
    },
    /// The Taylor polynomial in `var` at `at` to `degree`, simplified.
    Taylor {
        /// The variable.
        var: String,
        /// The point, in input syntax.
        at: String,
        /// The degree.
        degree: u32,
        /// The Branch option of the final Simplify.
        branch: acas_engine::Branch,
    },
}

/// What the MCP server asks of the app state.
#[derive(Clone, Debug, PartialEq)]
pub enum McpRequestKind {
    /// Run an engine operation on the parsed `expr` and append the results as entries (not
    /// when `transient`); the response goes to the reply channel when the job answers.
    RunOp {
        /// The expression, in input syntax (`#n` works).
        expr: String,
        /// The operation to run.
        op: McpOp,
        /// The tool's name, recorded in the results' provenance.
        command: String,
        /// The job's time limit in milliseconds.
        time_limit_ms: u64,
        /// The evaluation order for this call, or `None` for the preference.
        order: Option<acas_engine::EvalOrder>,
        /// Reply without appending an entry to the session.
        transient: bool,
    },
    /// Cancel the pending engine job, if any.
    CancelRun,
    /// Tree substitution, appended as an entry like an engine result (not when `transient`).
    Substitute {
        /// The expression, in input syntax.
        expr: String,
        /// The `(from, to)` pairs, in input syntax.
        pairs: Vec<(String, String)>,
        /// Reply without appending an entry to the session.
        transient: bool,
    },
    /// Parse `expr` and reply with its canonical, LaTeX and MathML forms; no entry is
    /// added and no engine job runs.
    Parse {
        /// The expression, in input syntax.
        expr: String,
    },
    /// Parse `text` and append it as an authored entry; a trailing `=` starts the guess job,
    /// which appends `expr = result` and replies that entry's line when it answers.
    Append {
        /// The input text.
        text: String,
    },
    /// Append a definition `lhs := rhs`.
    Define {
        /// The left side, in input syntax.
        lhs: String,
        /// The right side, in input syntax.
        rhs: String,
    },
    /// Append a declaration of `name` in `domain` (`positive`, `real`, …).
    Declare {
        /// The variable name.
        name: String,
        /// The domain word.
        domain: String,
    },
    /// Append a declaration of `name` in `domain` (`real` or `integer`) with an `interval` of
    /// exact bounds such as `(1, inf)`: `name :∈ Real (1, inf)`.
    DeclareInterval {
        /// The variable name.
        name: String,
        /// The domain word.
        domain: String,
        /// The interval of exact bounds, in input syntax.
        interval: String,
    },
    /// Append a function definition `name(params…) := body`, registering `name` as a function of
    /// that arity.
    DeclareFunction {
        /// The function name.
        name: String,
        /// The parameter names.
        params: Vec<String>,
        /// The body, in input syntax.
        body: String,
    },
    /// Append a vector definition `name := [values…]`.
    DeclareVector {
        /// The vector name.
        name: String,
        /// The components, in input syntax.
        values: Vec<String>,
    },
    /// Append a matrix definition `name := [[…], …]` — rows of equal length.
    DeclareMatrix {
        /// The matrix name.
        name: String,
        /// The rows, each a list of cells in input syntax.
        rows: Vec<Vec<String>>,
    },
    /// List the entries, one `#n: …` line each.
    Entries,
    /// List the entries as a vector of their `#n: …` lines, for the `acas://entries`
    /// resource's JSON array body.
    EntriesLines,
    /// One entry by its 1-based position.
    Entry {
        /// The 1-based position.
        n: usize,
    },
    /// Show how the entry at the 1-based position `n` was obtained: its `#n` line and its
    /// provenance as a `from: …` line.
    Steps {
        /// The 1-based position.
        n: usize,
    },
    /// Start a new session like the window's New command, without the unsaved-changes form;
    /// refused while an engine job runs.
    Reset,
    /// Without a topic, list the library's topics, one line each; with a topic's id, load it
    /// as the Library menu does and reply one line per definition added.
    Library {
        /// The topic's id, or `None` for the list.
        topic: Option<String>,
    },
    /// Undo the last session change and reply the new entries list.
    Undo,
    /// Redo the last undone change and reply the new entries list.
    Redo,
    /// List the session's settings, one `name = value` line each.
    Settings,
    /// Set one session setting to `value` (`name` is `input_mode`, `implicit_mul`, `domain`,
    /// `angle_unit`, `precision`, `digits`, `radix_in` or `radix_out`), one undo step, and
    /// reply the changed `name = value` line.
    SetSetting {
        /// The setting's name.
        name: String,
        /// The new value, as the session file spells it.
        value: String,
    },
    /// Save the session to `path` (the caller checked the path policy); a successful save
    /// adopts `path` as the session's file and marks the session clean, a failed one changes
    /// nothing.
    Save {
        /// The file path.
        path: String,
    },
    /// Install the session saved at `path` like the window's Open command, without the
    /// unsaved-changes form (the caller checked the path policy); refused while an engine job
    /// runs.
    Open {
        /// The file path.
        path: String,
    },
    /// Append each of `exprs` as an entry and add its plot target(s) as curve(s), when each is
    /// plottable, and render them together; the reply is the 1-based curve indices and the
    /// SVG document. With `transient`, no entry is appended and the curves' source is `None`;
    /// with `set_view`, the requested view is also written into the session's plot view. One
    /// expression may yield several curves (a family or a list split per element), but a list
    /// holding an inequality or a chain is one region curve, drawn filled with its strict
    /// boundaries dashed; `t_min`/`t_max` set the parameter range of parametric curves and
    /// `points` draws them as that many dots.
    PlotAdd {
        /// The expressions, in input syntax.
        exprs: Vec<String>,
        /// The view's left edge; -10 by default.
        xmin: Option<f64>,
        /// The view's right edge; 10 by default.
        xmax: Option<f64>,
        /// The view's bottom edge; -10 by default.
        ymin: Option<f64>,
        /// The view's top edge; 10 by default.
        ymax: Option<f64>,
        /// The picture's width in pixels; 600 by default.
        width: Option<u32>,
        /// The picture's height in pixels; 400 by default.
        height: Option<u32>,
        /// Add the curves without appending an authored entry per expression.
        transient: bool,
        /// Write the requested view into the session's plot view.
        set_view: bool,
        /// The parameter range's lower bound of a parametric curve, in input syntax; -pi by
        /// default. Ignored for the other curve kinds.
        t_min: Option<String>,
        /// The parameter range's upper bound of a parametric curve, in input syntax; pi by
        /// default. Ignored for the other curve kinds.
        t_max: Option<String>,
        /// Draw a parametric curve as this many dots (discrete mode), a whole number
        /// from 2 to 10000. Ignored for the other curve kinds.
        points: Option<u32>,
    },
    /// Capture a picture of `target` — `window`, `entries` or `plot` — and reply its PNG
    /// bytes. Headless, only `plot` is answered (the session's curves rasterized); windowed,
    /// the app captures its own pixels for all three.
    Screenshot {
        /// What to capture: `window`, `entries` or `plot`.
        target: String,
    },
}

impl McpRequestKind {
    /// Whether `target` names a [`McpRequestKind::Screenshot`] target: `window`, `entries` or
    /// `plot`.
    pub fn is_screenshot_target(target: &str) -> bool {
        matches!(target, "window" | "entries" | "plot")
    }

    /// The error for a `screenshot` request whose `target` is none of the three targets.
    pub fn unknown_screenshot_target(target: &str) -> String {
        format!("unknown screenshot target \"{target}\": expected window, entries or plot")
    }
}

/// One request from the MCP server.
#[derive(Clone, Debug)]
pub struct McpRequest {
    /// What to do.
    pub kind: McpRequestKind,
    /// Where the answer goes.
    pub reply: ReplyTx,
}

impl PartialEq for McpRequest {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

/// The three printed forms of a parsed expression.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedForms {
    /// The canonical text.
    pub canonical: String,
    /// The LaTeX form.
    pub latex: String,
    /// The MathML form.
    pub mathml: String,
}

/// The answer to an [`McpRequest`].
#[derive(Clone, Debug, PartialEq)]
pub enum McpReply {
    /// A text result, or the error message.
    Text(Result<String, String>),
    /// A parsed expression's three forms, or the parse error's message.
    Parse(Result<ParsedForms, String>),
    /// An engine response, plus the first appended result entry's 1-based position when the
    /// results landed as entries, and the number style the reply's results are written in.
    Engine {
        /// The engine's answer.
        response: EngineResponse,
        /// The first result entry's 1-based position, when results were appended.
        entry: Option<usize>,
        /// The number style of the run's reply: the session's output radix with the digits the
        /// run asked for (see `run::reply_style`).
        style: NumberStyle,
    },
    /// The plotted curves' 1-based indices and their shared SVG document, or why they are not
    /// plottable.
    Plot(Result<(Vec<usize>, String), String>),
    /// The entries list as its `#n: …` lines, one per entry.
    Lines(Vec<String>),
    /// A PNG picture's bytes, for the `screenshot` tool's image content.
    Image(Vec<u8>),
}

/// Applies an [`McpRequest`] in `update()`: mutates `state`, starts jobs as effects, and sends
/// the reply (immediately, or when the started job answers). Every expression argument is
/// diagnosed before anything is appended — an append changes the parse context — and the
/// request's warning rides to its reply: a `warning:` line on a text reply, the engine reply's
/// warning field (see [`run_warning`], [`built_op_warning`], [`arguments_warning`]).
pub(crate) fn apply(state: &mut AppState, registry: &Registry, request: McpRequest) -> Vec<Effect> {
    let McpRequest { kind, reply } = request;
    let reply = (*reply.0).clone();
    match kind {
        McpRequestKind::RunOp {
            expr,
            op,
            command,
            time_limit_ms,
            order,
            transient,
        } => {
            // Diagnosed when the request arrives: the job answers later, when appends may have
            // changed the parse context.
            let warning = run_warning(state, &expr, &op);
            match engine_op(state, &expr, &op) {
                // No reply yet: the started job's answer goes out on the channel (run::engine_done).
                Ok(built) => {
                    let warning = built_op_warning(state, &op, built.expr(), warning);
                    let refs = entry_refs(state, &expr);
                    run::start_mcp(
                        state,
                        built,
                        &command,
                        refs,
                        run::McpRunOptions {
                            time_limit_ms,
                            order,
                            transient,
                        },
                        warning,
                        reply,
                    )
                }
                Err(error) => {
                    send(&reply, McpReply::Text(Err(error)));
                    Vec::new()
                }
            }
        }
        McpRequestKind::CancelRun => {
            let effects = run::cancel_mcp(state);
            send(&reply, McpReply::Text(Ok("cancelled".to_owned())));
            effects
        }
        // A trailing `=` starts the guess job and the reply goes out when the job answers.
        McpRequestKind::Append { text } => append_mcp(state, registry, text, reply),
        kind => {
            answer(state, &kind, &reply);
            Vec::new()
        }
    }
}

/// The warning of a run request's expression arguments: the [`parse_warning`] of the expression
/// and of the operation's arguments given in input syntax, the distinct messages joined by
/// `; `; `None` when there are none. The variable arguments are names, not expressions, so they
/// are not diagnosed. The calculus tools give the variable apart from the body, so their `var`
/// counts as the variable of an enclosing `diff`/`int`/`lim` call for the expression argument
/// (see [`parse_messages`]).
fn run_warning(state: &AppState, expr: &str, op: &McpOp) -> Option<String> {
    let bound = match op {
        McpOp::Diff { var, .. } | McpOp::Integrate { var, .. } | McpOp::Limit { var, .. } => {
            Some(var.as_str())
        }
        _ => None,
    };
    let mut arguments: Vec<&str> = Vec::new();
    match op {
        McpOp::SolveGeneral { lower, upper, .. }
        | McpOp::Integrate { lower, upper, .. }
        | McpOp::Sum { lower, upper, .. }
        | McpOp::Product { lower, upper, .. } => {
            arguments.extend(lower.as_deref());
            arguments.extend(upper.as_deref());
        }
        McpOp::Limit { at, .. } | McpOp::Taylor { at, .. } => arguments.push(at.as_str()),
        _ => {}
    }
    join_messages(
        parse_messages(state, expr, bound, Lang::En)
            .into_iter()
            .chain(
                arguments
                    .iter()
                    .flat_map(|text| parse_messages(state, text, None, Lang::En)),
            ),
    )
}

/// The request's warning with the index warnings of the built operation appended. The sum,
/// product and limit tools take the variable apart from the body, so their built node can hold
/// a name subscripted with that variable which the typed texts alone do not show. The other
/// operations build no binder around the expression, so their built node is left alone — a
/// Simplify of a reference must not warn again. Each message appears once.
fn built_op_warning(
    state: &AppState,
    op: &McpOp,
    built: &Expr,
    warning: Option<String>,
) -> Option<String> {
    if !matches!(
        op,
        McpOp::Sum { .. } | McpOp::Product { .. } | McpOp::Limit { .. }
    ) {
        return warning;
    }
    merge_built_warnings(state, built, warning, Lang::En)
}

/// The warning of several expression arguments: each text's [`parse_warning`], diagnosed in the
/// session's current parse context before anything is appended — an append changes the context —
/// the distinct messages joined by `; `, so one `warning:` line carries them all; `None` when
/// there are none.
fn arguments_warning<'a>(
    state: &AppState,
    texts: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    join_messages(
        texts
            .into_iter()
            .flat_map(|text| parse_messages(state, text, None, Lang::En)),
    )
}

/// Builds the [`EngineOp`] of an MCP run request from the input-syntax `expr` and `op`, both
/// parsed with the session's context (`#n` resolves through it); the calculus operations
/// become a Simplify of the built node, which the engine evaluates. The error message is the
/// reply when a text does not parse, the request's shape is wrong, or the built operation binds
/// a reserved constant as a binder's variable.
fn engine_op(state: &AppState, expr: &str, op: &McpOp) -> Result<EngineOp, String> {
    let expr = parse_expr(state, expr)?;
    let op = match op {
        McpOp::Simplify { options } => EngineOp::Simplify {
            expr,
            options: *options,
        },
        McpOp::Expand { vars } => EngineOp::Expand {
            expr,
            vars: names(vars),
        },
        McpOp::Factor { amount, vars } => EngineOp::Factor {
            expr,
            amount: factor_amount(amount.as_deref()),
            vars: names(vars),
        },
        McpOp::Approximate { digits } => EngineOp::Approximate {
            expr,
            digits: digits
                .or(state.session.settings().digits)
                .unwrap_or(MCP_DEFAULT_DIGITS),
        },
        McpOp::Solve { vars } => EngineOp::Solve {
            expr,
            vars: names(vars),
        },
        McpOp::SolveGeneral { var, lower, upper } => EngineOp::SolveGeneral {
            expr,
            var: var.as_deref().map(unknown_name),
            interval: parsed_limits(state, lower, upper)?,
        },
        McpOp::Check => EngineOp::Check(expr),
        McpOp::Diff {
            var, order, branch, ..
        } => node_op(
            Head::Diff,
            vec![expr, sym(var), int(u64::from(*order))],
            *branch,
        ),
        McpOp::Integrate {
            var,
            lower,
            upper,
            branch,
        } => {
            let children = match parsed_limits(state, lower, upper)? {
                Some((lower, upper)) => vec![expr, sym(var), lower, upper],
                None => vec![expr, sym(var)],
            };
            node_op(Head::Integral, children, *branch)
        }
        McpOp::Sum {
            var,
            lower,
            upper,
            branch,
        } => node_op(
            Head::Sum,
            bounded_children(state, expr, var, lower, upper)?,
            *branch,
        ),
        McpOp::Product {
            var,
            lower,
            upper,
            branch,
        } => node_op(
            Head::Product,
            bounded_children(state, expr, var, lower, upper)?,
            *branch,
        ),
        McpOp::Limit {
            var,
            at,
            side,
            branch,
            ..
        } => {
            let mut children = vec![expr, sym(var), parse_expr(state, at)?];
            if let Some(side) = side {
                match side.to_lowercase().as_str() {
                    "left" => children.push(sym("left")),
                    "right" => children.push(sym("right")),
                    other => {
                        return Err(format!("unknown side \"{other}\": expected left or right"));
                    }
                }
            }
            node_op(Head::Limit, children, *branch)
        }
        McpOp::Taylor {
            var,
            at,
            degree,
            branch,
        } => node_op(
            Head::Taylor,
            vec![
                expr,
                sym(var),
                parse_expr(state, at)?,
                int(u64::from(*degree)),
            ],
            *branch,
        ),
    };
    // A reserved constant as a binder's variable is a tool error here, before any job runs and
    // before an entry is appended.
    if let Some(name) = reserved_bound_variable(op.expr()) {
        return Err(reserved_variable_message(name));
    }
    // A calculus node around a relation is refused here: the engine reads its request as text.
    as_reloaded(op.expr()).map_err(|error| error.to_string())?;
    Ok(op)
}

/// A calculus operation as an engine operation: the built `node(head, children)` run as a
/// Simplify with the given Branch (the other options default), which the engine evaluates.
fn node_op(head: Head, children: Vec<Expr>, branch: Branch) -> EngineOp {
    EngineOp::Simplify {
        expr: node(head, children),
        options: SimplifyOptions {
            branch,
            ..SimplifyOptions::default()
        },
    }
}

/// The optional `lower`/`upper` limits of a request: the pair parsed with the session's
/// context (`#n` works) when both are given, `None` when neither is. One limit alone is the
/// error — a half-bounded request cannot run.
fn parsed_limits(
    state: &AppState,
    lower: &Option<String>,
    upper: &Option<String>,
) -> Result<Option<(Expr, Expr)>, String> {
    match (lower, upper) {
        (Some(lower), Some(upper)) => {
            Ok(Some((parse_expr(state, lower)?, parse_expr(state, upper)?)))
        }
        (None, None) => Ok(None),
        _ => Err("give both lower and upper, or neither".to_owned()),
    }
}

/// The children of a bounded node (`sum`/`prod`): the expression, the variable and both bounds,
/// the bounds parsed with the session's context (`#n` works). Both bounds are required — the
/// typed forms always take them; one bound alone is the error.
fn bounded_children(
    state: &AppState,
    expr: Expr,
    var: &str,
    lower: &Option<String>,
    upper: &Option<String>,
) -> Result<Vec<Expr>, String> {
    let (Some(lower), Some(upper)) = (lower, upper) else {
        return Err("give both lower and upper".to_owned());
    };
    Ok(vec![
        expr,
        sym(var),
        parse_expr(state, lower)?,
        parse_expr(state, upper)?,
    ])
}

/// Applies a request that answers at once — every kind but `RunOp`, `CancelRun` and `Append`,
/// which [`apply`] routes to the job or append paths: mutates `state` and sends the one reply
/// on `reply`.
fn answer(state: &mut AppState, kind: &McpRequestKind, reply: &Sender<McpReply>) {
    match kind {
        // Started or answered in `apply` itself: a run's or cancel's reply goes out in
        // `run::engine_done`, a plain append is answered at once there, and a trailing `=`
        // starts the guess job whose reply goes out when it answers.
        McpRequestKind::RunOp { .. }
        | McpRequestKind::CancelRun
        | McpRequestKind::Append { .. } => {}
        McpRequestKind::Substitute {
            expr,
            pairs,
            transient,
        } => substitute_entry(state, expr, pairs, *transient, reply),
        McpRequestKind::Parse { expr } => parse_forms(state, expr, reply),
        McpRequestKind::Define { lhs, rhs } => {
            // The definition is parsed as one typed line, so its warning is diagnosed on that
            // line: the parser reads the left side of `:=` in word mode, and the diagnosis reads
            // it the same way.
            let text = format!("{lhs} := {rhs}");
            let warning = parse_warning(state, &text, Lang::En);
            append_typed(state, &text, warning, reply)
        }
        McpRequestKind::Declare { name, domain } => declare(state, name, domain, None, reply),
        McpRequestKind::DeclareInterval {
            name,
            domain,
            interval,
        } => declare(state, name, domain, Some(interval), reply),
        McpRequestKind::DeclareFunction { name, params, body } => {
            declare_function(state, name, params, body, reply)
        }
        McpRequestKind::DeclareVector { name, values } => {
            declare_vector(state, name, values, reply)
        }
        McpRequestKind::DeclareMatrix { name, rows } => declare_matrix(state, name, rows, reply),
        McpRequestKind::Entries => send(reply, McpReply::Text(Ok(entries_text(state)))),
        McpRequestKind::EntriesLines => send(reply, McpReply::Lines(entries_lines(state))),
        McpRequestKind::Entry { n } => entry_reply(state, *n, reply, |n, entry| {
            McpReply::Text(Ok(entry_text(&state.session, n, entry)))
        }),
        // The entry's `#n` line, then its origin as a `from: …` line: the command's name with
        // its inputs' positions, or `typed` for an authored entry.
        McpRequestKind::Steps { n } => entry_reply(state, *n, reply, |n, entry| {
            let origin = state
                .session
                .origin_text(entry.id, str::to_owned)
                .unwrap_or_else(|| "typed".to_owned());
            McpReply::Text(Ok(format!(
                "{}\nfrom: {}",
                entry_text(&state.session, n, entry),
                origin
            )))
        }),
        // Reset and Open are refused while an engine job runs: the busy message is the reply.
        McpRequestKind::Reset | McpRequestKind::Open { .. } if state.busy() => {
            send(reply, McpReply::Text(Err(BUSY_MESSAGE.to_owned())));
        }
        McpRequestKind::Reset => reset_reply(state, reply),
        McpRequestKind::Library { topic } => {
            send(reply, McpReply::Text(library_text(state, topic.as_deref())));
        }
        McpRequestKind::Undo => undo_redo_reply(state, true, reply),
        McpRequestKind::Redo => undo_redo_reply(state, false, reply),
        McpRequestKind::Settings => send(
            reply,
            McpReply::Text(Ok(settings_text(state.session.settings()))),
        ),
        McpRequestKind::SetSetting { name, value } => set_setting_reply(state, name, value, reply),
        McpRequestKind::Save { path } => send(reply, McpReply::Text(save(state, path))),
        McpRequestKind::Open { path } => send(reply, McpReply::Text(open(state, path))),
        McpRequestKind::PlotAdd { .. } => send(reply, McpReply::Plot(plot_add_svg(state, kind))),
        McpRequestKind::Screenshot { target } => screenshot_reply(state, target, reply),
    }
}

/// Sends the reply for the entry at the 1-based position `n`: `make(n, entry)` builds it from the
/// entry, and a position with no entry gets the `no entry #n` error.
fn entry_reply(
    state: &AppState,
    n: usize,
    reply: &Sender<McpReply>,
    make: impl FnOnce(usize, &Entry) -> McpReply,
) {
    match state.session.by_position(n) {
        Some(entry) => send(reply, make(n, entry)),
        None => send(reply, McpReply::Text(Err(format!("no entry #{n}")))),
    }
}

/// The MCP `library`: the list of topics, or the load of one with a line for each definition
/// added, `#n: signature — doc`, and one naming those already in the session. An unknown id
/// is an error that lists the ids.
fn library_text(state: &mut AppState, id: Option<&str>) -> Result<String, String> {
    let catalog = Library::embedded()?;
    let Some(id) = id else {
        let lines: Vec<String> = catalog
            .topics()
            .iter()
            .map(|topic| {
                format!(
                    "{} — {} ▸ {}: {}",
                    topic.id,
                    topic.area,
                    topic.title,
                    defined_names(topic.items.iter())
                )
            })
            .collect();
        return Ok(lines.join("\n"));
    };
    let Some(topic) = catalog.topic(id) else {
        let ids: Vec<&str> = catalog.topics().iter().map(|t| t.id.as_str()).collect();
        return Err(format!(
            "unknown library topic {id}; the topics are: {}",
            ids.join(", ")
        ));
    };
    let loaded = library::load(state, topic)?;
    let mut lines: Vec<String> = loaded
        .added
        .iter()
        .filter_map(|&(entry, item)| {
            let Item::Entry { doc, .. } = item else {
                return None;
            };
            let n = state.session.position_of(entry)?;
            Some(format!("#{n}: {} — {doc}", item.signature()?))
        })
        .collect();
    if !loaded.present.is_empty() {
        lines.push(format!(
            "already in the session: {}",
            defined_names(loaded.present.into_iter())
        ));
    }
    Ok(lines.join("\n"))
}

/// The names the definitions among `items` define, joined with `, `.
fn defined_names<'a>(items: impl Iterator<Item = &'a Item>) -> String {
    items.filter_map(Item::name).collect::<Vec<_>>().join(", ")
}

/// The MCP `undo`/`redo` (`undo` picks which): undoes or redoes the last session change and
/// replies the new entries list; when the session did not change there was nothing to undo or
/// redo, and the reply says so.
fn undo_redo_reply(state: &mut AppState, undo: bool, reply: &Sender<McpReply>) {
    let changed = crate::update::undo_redo(state, undo);
    let text = if changed {
        entries_text(state)
    } else if undo {
        "nothing to undo".to_owned()
    } else {
        "nothing to redo".to_owned()
    };
    send(reply, McpReply::Text(Ok(text)));
}

/// The MCP `settings`: the session's settings as one `name = value` line each — the eight
/// settings in a fixed order, spelled as the session file spells them (`digits` as its number,
/// or `default` when the session leaves it to the surface), then the assumptions as typed joined
/// with `", "`, or `(none)` when there are none. When the input base is not 10, one more line
/// follows the assumptions: `note: typed numbers are read in base N`.
fn settings_text(settings: &SessionSettings) -> String {
    let assumptions = if settings.assumptions.is_empty() {
        "(none)".to_owned()
    } else {
        settings.assumptions.join(", ")
    };
    let digits = match settings.digits {
        Some(digits) => digits.to_string(),
        None => "default".to_owned(),
    };
    let mut text = format!(
        "input_mode = {}\n\
         implicit_mul = {}\n\
         domain = {}\n\
         angle_unit = {}\n\
         precision = {}\n\
         digits = {digits}\n\
         radix_in = {}\n\
         radix_out = {}\n\
         assumptions = {assumptions}",
        name_of(&INPUT_MODES, settings.input_mode),
        name_of(&IMPLICIT_MULS, settings.implicit_mul),
        name_of(&DOMAINS, settings.domain),
        name_of(&ANGLE_UNITS, settings.angle_unit),
        name_of(&PRECISIONS, settings.precision),
        settings.radix_in,
        settings.radix_out,
    );
    // Base 10 reads typed numbers as they are written, so it gets no note.
    if settings.radix_in != RADIX_TEN {
        let _ = write!(
            text,
            "\nnote: typed numbers are read in base {}",
            settings.radix_in
        );
    }
    text
}

/// The MCP `set_setting`: parses `name`/`value` into the change they pick — an unknown name or
/// value is the error reply listing the choices — and applies it: one undo step through
/// [`Session::set_settings`], skipped when the value is already the current one. The reply
/// is the changed `name = value` line only.
fn set_setting_reply(state: &mut AppState, name: &str, value: &str, reply: &Sender<McpReply>) {
    match parse_setting(name, value) {
        Ok((change, spelling)) => {
            let mut settings = state.session.settings().clone();
            change.apply(&mut settings);
            state.commit_settings(settings);
            send(reply, McpReply::Text(Ok(format!("{name} = {spelling}"))));
        }
        Err(error) => send(reply, McpReply::Text(Err(error))),
    }
}

/// What one `set_setting` request changes in the session's settings.
enum SettingChange {
    /// One of the window's two-valued Session submenu picks.
    Menu(Setting),
    /// The precision mode.
    Precision(acas_session::Precision),
    /// The significant digits; `None` is the surface's own default.
    Digits(Option<u32>),
    /// The base typed numbers are read in (`radix_in`).
    RadixIn(u32),
    /// The base results are written in (`radix_out`).
    RadixOut(u32),
}

impl SettingChange {
    /// Applies the change to `settings`.
    fn apply(&self, settings: &mut SessionSettings) {
        match self {
            SettingChange::Menu(setting) => setting.apply(settings),
            SettingChange::Precision(precision) => settings.precision = *precision,
            SettingChange::Digits(digits) => settings.digits = *digits,
            SettingChange::RadixIn(radix) => settings.radix_in = *radix,
            SettingChange::RadixOut(radix) => settings.radix_out = *radix,
        }
    }
}

/// One `set_setting` request's `name`/`value` as the [`SettingChange`] they pick, with the value's
/// spelling for the reply; an unknown name or value is the error message listing the expected
/// choices.
fn parse_setting(name: &str, value: &str) -> Result<(SettingChange, String), String> {
    match name {
        "input_mode" => setting_value(&INPUT_MODES, name, value).map(|(spelling, mode)| {
            (
                SettingChange::Menu(Setting::InputMode(mode)),
                spelling.to_owned(),
            )
        }),
        "implicit_mul" => setting_value(&IMPLICIT_MULS, name, value).map(|(spelling, mul)| {
            (
                SettingChange::Menu(Setting::Multiplication(mul)),
                spelling.to_owned(),
            )
        }),
        "domain" => setting_value(&DOMAINS, name, value).map(|(spelling, domain)| {
            (
                SettingChange::Menu(Setting::Domain(domain)),
                spelling.to_owned(),
            )
        }),
        "angle_unit" => setting_value(&ANGLE_UNITS, name, value).map(|(spelling, unit)| {
            (
                SettingChange::Menu(Setting::Angles(unit)),
                spelling.to_owned(),
            )
        }),
        "precision" => setting_value(&PRECISIONS, name, value).map(|(spelling, precision)| {
            (SettingChange::Precision(precision), spelling.to_owned())
        }),
        "digits" => parse_digits(value).map(|digits| {
            let spelling = match digits {
                Some(digits) => digits.to_string(),
                None => "default".to_owned(),
            };
            (SettingChange::Digits(digits), spelling)
        }),
        "radix_in" => {
            parse_radix(name, value).map(|radix| (SettingChange::RadixIn(radix), radix.to_string()))
        }
        "radix_out" => parse_radix(name, value)
            .map(|radix| (SettingChange::RadixOut(radix), radix.to_string())),
        _ => Err(format!(
            "unknown setting \"{name}\": expected input_mode, implicit_mul, domain, angle_unit, \
             precision, digits, radix_in or radix_out"
        )),
    }
}

/// The `digits` setting's `value` as written: `default` gives `None` (back to the surface's own
/// default), a whole number from 1 to 100 of ASCII digits (no sign, no point) gives
/// `Some(digits)`; anything else is the error naming what is accepted.
fn parse_digits(value: &str) -> Result<Option<u32>, String> {
    if value == "default" {
        return Ok(None);
    }
    match ascii_whole(value, acas_session::MIN_DIGITS, acas_session::MAX_DIGITS) {
        Some(digits) => Ok(Some(digits)),
        None => Err(format!(
            "unknown value \"{value}\" for digits: expected a whole number from 1 to 100, \
             or default"
        )),
    }
}

/// The `radix_in`/`radix_out` setting's `value`: a whole number from 2 to 36 of ASCII digits
/// (no sign, no point); anything else is the error naming what is accepted.
fn parse_radix(name: &str, value: &str) -> Result<u32, String> {
    match ascii_whole(value, acas_session::MIN_RADIX, acas_session::MAX_RADIX) {
        Some(radix) => Ok(radix),
        None => Err(format!(
            "unknown value \"{value}\" for {name}: expected a whole number from 2 to 36"
        )),
    }
}

/// `value` as a whole number of ASCII digits (no sign, no point) within `min..=max`:
/// `Some(value)`, or `None` for anything else.
fn ascii_whole(value: &str, min: u32, max: u32) -> Option<u32> {
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        value
            .parse::<u32>()
            .ok()
            .filter(|number| (min..=max).contains(number))
    } else {
        None
    }
}

/// The `value` of a `set_setting` request as one of `options`' (name, value) pairs, with its
/// spelling; an unknown value is the error naming the valid spellings.
fn setting_value<T: Copy>(
    options: &[(&'static str, T)],
    name: &str,
    value: &str,
) -> Result<(&'static str, T), String> {
    options
        .iter()
        .find(|(spelling, _)| *spelling == value)
        .copied()
        .ok_or_else(|| {
            let expected = options
                .iter()
                .map(|(spelling, _)| *spelling)
                .collect::<Vec<_>>()
                .join(", ");
            format!("unknown value \"{value}\" for {name}: expected {expected}")
        })
}

/// The MCP `substitute`: parses `expr` and every pair first — the parse context borrows the
/// session, so nothing is appended before all texts parse — then substitutes and appends the
/// result as a `substitute` command entry, replying its `#n` line; the first parse error is
/// the reply. With `transient`, nothing is appended and the reply is the result's canonical
/// text, without a `#n:` prefix. The warning of all the texts is diagnosed before anything is
/// appended and rides to the reply as its last `warning:` line.
fn substitute_entry(
    state: &mut AppState,
    expr: &str,
    pairs: &[(String, String)],
    transient: bool,
    reply: &Sender<McpReply>,
) {
    let warning = arguments_warning(
        state,
        std::iter::once(expr).chain(
            pairs
                .iter()
                .flat_map(|(from, to)| [from.as_str(), to.as_str()]),
        ),
    );
    let parsed = parse_expr(state, expr).and_then(|expr| {
        pairs
            .iter()
            .map(|(from, to)| Ok((parse_expr(state, from)?, parse_expr(state, to)?)))
            .collect::<Result<Vec<(Expr, Expr)>, String>>()
            .map(|pairs| (expr, pairs))
    });
    match parsed {
        Ok((expr, pairs)) => {
            let substituted = substitute(&expr, &pairs);
            // A transient call replies the result's canonical text alone; no entry is appended.
            if transient {
                let text = as_reloaded(&substituted)
                    .map(|result| result_text(state, &result))
                    .map_err(|error| error.to_string());
                send(
                    reply,
                    McpReply::Text(text.map(|text| with_warning(text, warning.as_deref()))),
                );
                return;
            }
            let provenance = Provenance::Command {
                command: "substitute".to_owned(),
                inputs: Vec::new(),
                selection: None,
                args: BTreeMap::new(),
                settings: state.session.settings().clone(),
            };
            append_and_reply(state, substituted, None, provenance, warning, reply);
        }
        Err(error) => send(reply, McpReply::Text(Err(error))),
    }
}

/// A result's reply text: its base-10 canonical text, plus a `base N: …` line with the result
/// written in the session's output base (see [`print_canonical_in`]) when that base is not 10.
fn result_text(state: &AppState, result: &Expr) -> String {
    let mut text = print_canonical(result);
    let settings = state.session.settings();
    // Base 10 writes the result as it is, so it gets no base line.
    if settings.radix_out != RADIX_TEN {
        let style = display_style(settings, MCP_DEFAULT_DIGITS);
        let _ = write!(
            text,
            "\nbase {}: {}",
            style.radix,
            print_canonical_in(result, &style)
        );
    }
    text
}

/// The MCP `parse`: parses `text` in the session's parse context and replies its three printed
/// forms — canonical text, LaTeX and MathML — without appending an entry or starting a job;
/// the parse error's message is the reply on failure.
fn parse_forms(state: &AppState, text: &str, reply: &Sender<McpReply>) {
    let forms = parse_expr(state, text).map(|expr| ParsedForms {
        canonical: print_canonical(&expr),
        latex: print_latex(&expr),
        mathml: print_mathml(&expr, None, &MathTheme::default()),
    });
    send(reply, McpReply::Parse(forms));
}

/// The MCP `append`: a leading `"` makes `text` a comment (see [`comment_line`]) — a non-empty
/// one is appended and replied its `#n` line, an empty one or a link to a missing entry is
/// replied an error and appends nothing; a comment starts no job, and a job running does not
/// refuse it. Any other text is parsed with the session's parse context: a trailing `=` with
/// nothing after it (`Input::Guess`) starts the Simplify guess job like the window's trailing
/// `=` does, with the request's reply channel on the pending job — nothing is appended and
/// nothing is replied before the job answers (see `run::engine_done`); while a job already runs
/// the busy message is the reply and no job starts. The rest keeps the plain append: parsed,
/// appended as an authored entry and replied its `#n` line — or the parse error. A comment has
/// no expression to diagnose; any other text's warning is diagnosed before anything is appended
/// and rides to the reply — the last `warning:` line of the replied entry line, or the guess
/// job's target and reply plan.
fn append_mcp(
    state: &mut AppState,
    registry: &Registry,
    text: String,
    reply: Sender<McpReply>,
) -> Vec<Effect> {
    match comment_line(&text, &state.session) {
        Some(Ok(stored)) if stored.is_empty() => {
            send(&reply, McpReply::Text(Err("empty comment".to_owned())));
            Vec::new()
        }
        Some(Ok(stored)) => {
            let id = state.session.append_comment(stored);
            send(&reply, McpReply::Text(Ok(entry_line(state, id))));
            Vec::new()
        }
        Some(Err(error)) => {
            send(
                &reply,
                McpReply::Text(Err(describe_parse_error(&text, &error))),
            );
            Vec::new()
        }
        None => {
            // Diagnosed before the parse and any append, which change the parse context.
            let warning = parse_warning(state, &text, Lang::En);
            match parse_input(&text, &state.session.parse_context()) {
                Ok(Input::Guess(expr)) if !state.busy() => match registry.get(run::SIMPLIFY_ID) {
                    Some(spec) => run::start_guess_mcp(state, spec, expr, text, warning, reply),
                    None => Vec::new(),
                },
                // While a job already runs the busy message is the reply and no job starts.
                Ok(Input::Guess(_)) => {
                    send(&reply, McpReply::Text(Err(BUSY_MESSAGE.to_owned())));
                    Vec::new()
                }
                Ok(Input::Expr(_)) | Err(_) => {
                    append_typed(state, &text, warning, &reply);
                    Vec::new()
                }
            }
        }
    }
}

/// The plain MCP `append` — a text without a trailing `=` — and the `define`: parses `text`
/// and appends it as an authored entry with `text` as its input, replying the new entry's
/// `#n` line — or the parse error. `warning` is the text's parse warning, diagnosed by the
/// caller before anything is appended; the replied line carries it as its last `warning:`
/// line.
fn append_typed(
    state: &mut AppState,
    text: &str,
    warning: Option<String>,
    reply: &Sender<McpReply>,
) {
    match parse_expr(state, text) {
        Ok(expr) => append_and_reply(
            state,
            expr,
            Some(text.to_owned()),
            Provenance::Authored,
            warning,
            reply,
        ),
        Err(error) => send(reply, McpReply::Text(Err(error))),
    }
}

/// The MCP `declare`: the name must be a variable name — an invalid one replies an error and
/// appends nothing; the sign domains are intervals of the real line, so they declare `real`
/// plus the interval; anything else replies an error listing what is accepted — the canonical
/// [`DECLARATION_DOMAINS`] and [`DECLARATION_INTERVALS`] word lists. With `interval` (an
/// interval of exact bounds such as `(1, inf)`), the domain must be `real` or `integer` — else
/// the reply is `an interval goes with the domain real or integer` — and the declaration
/// `name :∈ Real (1, inf)` is parsed as typed; a bad interval replies an error and appends
/// nothing. Only the interval branch parses a typed expression, so only it has a warning to
/// diagnose — before the append, which changes the parse context — and the replied line carries
/// it as its last `warning:` line.
fn declare(
    state: &mut AppState,
    name: &str,
    domain: &str,
    interval: Option<&str>,
    reply: &Sender<McpReply>,
) {
    let Some(name) = declared_name(state, name, false, reply) else {
        return;
    };
    let domain = domain.to_lowercase();
    let word = domain.as_str();
    let interval_domain = matches!(word, "real" | "integer");
    let warning = match interval {
        Some(interval) if interval_domain => parse_warning(state, interval, Lang::En),
        _ => None,
    };
    let expr = match interval {
        Some(interval) if interval_domain => {
            let ctx = state.session.parse_context();
            match parse_declaration(&name, &capitalize_first(word), interval, &ctx) {
                Some(expr) => expr,
                None => {
                    return refuse(
                        reply,
                        format!(
                            "bad interval \"{interval}\": expected exact bounds such as \
                             (1, inf), [0, 5) or (-inf, -1]"
                        ),
                    );
                }
            }
        }
        Some(_) => {
            return refuse(
                reply,
                "an interval goes with the domain real or integer".to_owned(),
            );
        }
        None if DECLARATION_DOMAINS.contains(&word) => build::declare(&name, word, "all"),
        None if word != "all" && DECLARATION_INTERVALS.contains(&word) => {
            build::declare(&name, "real", word)
        }
        None => {
            let accepted = DECLARATION_DOMAINS
                .iter()
                .copied()
                .chain(
                    DECLARATION_INTERVALS
                        .iter()
                        .copied()
                        .filter(|interval| *interval != "all"),
                )
                .collect::<Vec<_>>()
                .join(", ");
            return refuse(
                reply,
                format!("unknown domain \"{domain}\": expected {accepted}"),
            );
        }
    };
    append_and_reply(state, expr, None, Provenance::Authored, warning, reply);
}

/// Replies an error text, appending nothing.
fn refuse(reply: &Sender<McpReply>, message: String) {
    send(reply, McpReply::Text(Err(message)));
}

/// The `name` of a `declare_*` request as a declarable name — a function name when
/// `reject_builtin`, else a variable name — sending the error reply that says why the name
/// is refused and returning `None` when it is not one.
fn declared_name(
    state: &AppState,
    name: &str,
    reject_builtin: bool,
    reply: &Sender<McpReply>,
) -> Option<String> {
    match checked_name_text(state, name, reject_builtin) {
        Ok(name) => Some(name),
        Err(error) => {
            refuse(reply, describe_name_error(name, &error));
            None
        }
    }
}

/// The MCP error message of a refused name `text`: why the [`NameError`] rejected it.
fn describe_name_error(text: &str, error: &NameError) -> String {
    match error {
        NameError::NotAName => {
            if text.trim().is_empty() {
                "the name is empty".to_owned()
            } else {
                format!("`{text}` is not a single name")
            }
        }
        NameError::Reserved(name) => {
            format!(
                "`{name}` is a reserved constant ({})",
                constant_meaning(name)
            )
        }
        NameError::Builtin(name) => format!("`{name}` is a built-in function"),
    }
}

/// Every `texts` parsed with the session's context: `Some(exprs)`, or the first parse error's
/// reply sent and `None` returned.
fn parse_all(state: &AppState, texts: &[String], reply: &Sender<McpReply>) -> Option<Vec<Expr>> {
    let mut exprs = Vec::with_capacity(texts.len());
    for text in texts {
        match parse_expr(state, text) {
            Ok(expr) => exprs.push(expr),
            Err(error) => {
                send(reply, McpReply::Text(Err(error)));
                return None;
            }
        }
    }
    Some(exprs)
}

/// The MCP `declare_function`: appends `name(params…) := body`, which registers the name as a
/// function of that arity. The name must be a function name (not a reserved constant or a
/// built-in function) and the parameters distinct variable names, and `body` must parse —
/// else an error reply and no entry. The parameters are names, not expressions, so only the
/// body is diagnosed — before the append — and the replied line carries the warning as its
/// last `warning:` line.
fn declare_function(
    state: &mut AppState,
    name: &str,
    params: &[String],
    body: &str,
    reply: &Sender<McpReply>,
) {
    let Some(name) = declared_name(state, name, true, reply) else {
        return;
    };
    let mut checked: Vec<String> = Vec::with_capacity(params.len());
    for param in params {
        match checked_name_text(state, param, true) {
            Ok(param) if !checked.contains(&param) => checked.push(param),
            Ok(_) => {
                return send(
                    reply,
                    McpReply::Text(Err(format!("parameter `{param}` is repeated"))),
                );
            }
            Err(error) => {
                return send(
                    reply,
                    McpReply::Text(Err(format!(
                        "parameter {}",
                        describe_name_error(param, &error)
                    ))),
                );
            }
        }
    }
    if checked.is_empty() {
        return send(
            reply,
            McpReply::Text(Err("at least one parameter".to_owned())),
        );
    }
    // Diagnosed before the append, which changes the parse context.
    let warning = parse_warning(state, body, Lang::En);
    let body = match parse_expr(state, body) {
        Ok(body) => body,
        Err(error) => return send(reply, McpReply::Text(Err(error))),
    };
    let expr = acas_expr::build::define(
        acas_expr::build::call(&name, checked.iter().map(|param| sym(param)).collect()),
        body,
    );
    append_and_reply(state, expr, None, Provenance::Authored, warning, reply);
}

/// The MCP `declare_vector`: appends `name := [values…]`. The name must be a variable name, every
/// value must parse — and there must be at least one — else an error reply and no entry. Every
/// value is diagnosed before the append, and the replied line carries their distinct messages
/// joined as one last `warning:` line.
fn declare_vector(state: &mut AppState, name: &str, values: &[String], reply: &Sender<McpReply>) {
    let Some(name) = declared_name(state, name, false, reply) else {
        return;
    };
    if values.is_empty() {
        return send(reply, McpReply::Text(Err("at least one value".to_owned())));
    }
    let warning = arguments_warning(state, values.iter().map(String::as_str));
    let Some(items) = parse_all(state, values, reply) else {
        return;
    };
    let expr = acas_expr::build::define(sym(&name), acas_expr::build::list(items));
    append_and_reply(state, expr, None, Provenance::Authored, warning, reply);
}

/// The MCP `declare_matrix`: appends `name := [[…], …]`. The name must be a variable name, the
/// rows non-empty and of equal length, and every cell must parse — else an error reply and no
/// entry. Every cell is diagnosed before the append, and the replied line carries their distinct
/// messages joined as one last `warning:` line.
fn declare_matrix(
    state: &mut AppState,
    name: &str,
    rows: &[Vec<String>],
    reply: &Sender<McpReply>,
) {
    let Some(name) = declared_name(state, name, false, reply) else {
        return;
    };
    let Some(cols) = rows.first().map(Vec::len) else {
        return send(reply, McpReply::Text(Err("at least one row".to_owned())));
    };
    if cols == 0 || rows.iter().any(|row| row.len() != cols) {
        return send(
            reply,
            McpReply::Text(Err("rows of equal, non-empty length".to_owned())),
        );
    }
    let warning = arguments_warning(state, rows.iter().flatten().map(String::as_str));
    let mut parsed: Vec<Vec<Expr>> = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(cells) = parse_all(state, row, reply) else {
            return;
        };
        if cells.iter().any(is_relation_or_chain) {
            return send(
                reply,
                McpReply::Text(Err("a relation cannot be a matrix cell".to_owned())),
            );
        }
        parsed.push(cells);
    }
    let expr = acas_expr::build::define(sym(&name), acas_expr::build::matrix(parsed));
    append_and_reply(state, expr, None, Provenance::Authored, warning, reply);
}

/// Appends `expr` with `input` and `provenance` (see [`AppState::append_reloaded`]) and replies
/// the new entry's `#n` line, or the parser's error. `warning` is the request's parse warning,
/// diagnosed before the append; the replied line carries it as its last `warning:` line, and an
/// error stays as it is.
fn append_and_reply(
    state: &mut AppState,
    expr: Expr,
    input: Option<String>,
    provenance: Provenance,
    warning: Option<String>,
    reply: &Sender<McpReply>,
) {
    let line = state
        .append_reloaded(expr, input, provenance)
        .map(|id| entry_line(state, id))
        .map_err(|error| error.to_string());
    send(
        reply,
        McpReply::Text(line.map(|text| with_warning(text, warning.as_deref()))),
    );
}

/// The MCP `save`: saves the session to `path`, replying `saved N entries to {path}` — or the
/// error. On success only, `path` is adopted as the session's file and the session is marked
/// clean, so a mirrored window's title and dirty marker follow, like the window's Save As; a
/// failed save changes nothing. The recent-files list is left alone and nothing is persisted,
/// since a headless MCP server must not write the user's recent-files.
fn save(state: &mut AppState, path: &str) -> Result<String, String> {
    match state.session.save_to(Path::new(path)) {
        Ok(()) => {
            state.file = Some(PathBuf::from(path));
            state.saved_revision = state.session.revision();
            Ok(format!(
                "saved {} entries to {path}",
                state.session.entries().len()
            ))
        }
        Err(error) => Err(error.to_string()),
    }
}

/// The MCP `reset`: starts a new session like the window's New command
/// ([`files::new_session`]), without the unsaved-changes form, and replies `session reset`.
fn reset_reply(state: &mut AppState, reply: &Sender<McpReply>) {
    files::new_session(state);
    send(reply, McpReply::Text(Ok("session reset".to_owned())));
}

/// The MCP `open`: installs the file at `path` like the window's Open command
/// ([`files::install`]), without the unsaved-changes form, and replies
/// `opened {path}: N entries` — with ` (plot view reset)` appended when the file's plot view
/// was not usable and was reset to the default view. The file is loaded before the state is
/// touched, so a failure leaves everything unchanged.
fn open(state: &mut AppState, path: &str) -> Result<String, String> {
    match Session::load_from(Path::new(path)) {
        Ok(session) => {
            let count = session.entries().len();
            let view_reset = files::install(state, session, PathBuf::from(path));
            let mut message = format!("opened {path}: {count} entries");
            if view_reset {
                message.push_str(" (plot view reset)");
            }
            Ok(message)
        }
        Err(error) => Err(error.to_string()),
    }
}

/// The largest side of the picture the MCP `plot` renders, in pixels; each side runs from 1
/// to this.
const MAX_PICTURE_SIDE: u32 = 4096;

/// The MCP `plot add`: a picture side outside 1 to [`MAX_PICTURE_SIDE`] pixels or a view
/// range that is not usable (not finite with `min < max`) is refused before any expression
/// is parsed, adding nothing and leaving the session untouched. A `t_min`/`t_max` parameter
/// range or a `points` count that is invalid is likewise refused up front. Otherwise every
/// typed text is parsed, the session's definitions expanded, and each of its plot targets
/// classified, restricted to the domain the session's declarations give its variables, and
/// compiled first — a failure anywhere is the reply and adds nothing —
/// then each typed text lands as one authored entry (unless `transient`) and all the new
/// curves are added with one [`Session::add_curves`] call, so a text that yields several
/// targets is one undo step. Each curve is sampled over its parameter range (the default
/// −π..π when none was given) and the requested view and size, and all the curves are
/// rendered in one SVG, labelled with their domain; the reply is the curves' 1-based indices
/// and the SVG picture. With
/// `set_view` the requested view is written into the session's plot view, keeping its pane
/// options, so a mirrored window shows the same region as the SVG.
fn plot_add_svg(
    state: &mut AppState,
    kind: &McpRequestKind,
) -> Result<(Vec<usize>, String), String> {
    let McpRequestKind::PlotAdd {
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
    } = kind
    else {
        return Err("not a plot request".to_owned());
    };
    let size = (width.unwrap_or(600), height.unwrap_or(400));
    if !(1..=MAX_PICTURE_SIDE).contains(&size.0) || !(1..=MAX_PICTURE_SIDE).contains(&size.1) {
        return Err("width and height must be 1 to 4096 pixels".to_owned());
    }
    let view = View {
        x: (xmin.unwrap_or(-10.0), xmax.unwrap_or(10.0)),
        y: (ymin.unwrap_or(-10.0), ymax.unwrap_or(10.0)),
    };
    // The requested ranges on the session's current plot view; an unusable range — NaN,
    // infinite, reversed, or too narrow to move in f64 — is refused before any expression
    // is parsed, so nothing is appended and the session's view stays untouched.
    let plot_view = PlotView {
        x: view.x,
        y: view.y,
        ..*state.session.plot_view()
    };
    if !plot_view.is_usable() {
        return Err("the plot range must be finite with min < max".to_owned());
    }
    let angle = plot_angle(state.session.settings().angle_unit);
    let range = typed_range(state, t_min, t_max, angle)?;
    if let Some(n) = points
        && !(MIN_DISCRETE..=MAX_DISCRETE).contains(n)
    {
        return Err("points must be a whole number from 2 to 10000".to_owned());
    }
    // The parse context borrows the session, so every text is parsed, expanded, split,
    // classified and compiled before anything is appended: a failure leaves the session
    // untouched.
    let compiled = compile_targets(state, exprs, &range, *points, angle)?;
    // Like plotting a typed entry in the window: each typed text lands as one authored
    // entry and all its targets' curves point at it, so the legend shows `#n: …` — unless
    // the plot is transient, when no entry is appended and the source stays `None`.
    let base = state.session.curves().len();
    let mut new_curves = Vec::new();
    let mut svg_curves = Vec::new();
    for (text, expr, targets) in &compiled {
        let source = if *transient {
            None
        } else {
            Some(
                state
                    .session
                    .append(expr.clone(), Some(text.clone()), Provenance::Authored),
            )
        };
        for target in targets {
            // The curve's 0-based position, which picks its palette colour.
            let index = base + new_curves.len();
            new_curves.push(Curve {
                source,
                ..target.curve.clone()
            });
            let label = if targets.len() == 1 {
                text.clone()
            } else {
                print_canonical(&target.curve.expr)
            };
            svg_curves.push(SvgCurve {
                polylines: target.compiled.sample(
                    param_range(target.curve.range.as_ref(), angle),
                    &view,
                    size,
                ),
                rgb: PALETTE[index % PALETTE.len()],
                label: with_domain(label, &target.curve.domain),
                dots: target.compiled.style() == CurveStyle::Dots,
                fills: target.compiled.fill(&view, size),
                dashed: target.compiled.dashed(&view, size),
            });
        }
    }
    // One undo step for the whole request: the curves' 1-based indices follow their order.
    let indices = (base + 1..=base + new_curves.len()).collect::<Vec<_>>();
    state.session.add_curves(new_curves);
    // `set_view` writes the validated view into the session's plot, so a mirrored window pane
    // matches the returned SVG; the pane options (aspect lock, grid) are kept.
    if *set_view {
        state.session.set_plot_view(plot_view);
    }
    // A mirrored window shows the new curves: setting the last-shown place reveals a hidden
    // pane and changes nothing while the pane is already visible.
    state.session.set_pane(state.session.last_pane());
    let svg = render(&svg_curves, &view, size, true);
    Ok((indices, svg))
}

/// The parameter range `(min, max)` as typed in a `plot` request's `t_min`/`t_max`: each side
/// parsed with the session's parse context and evaluated as a constant in `angle`, a missing
/// side defaulting to `-pi`/`pi`; `None` when neither side is given. A side that fails is
/// `t_min: <message>`/`t_max: <message>`, a min not below its max is `t_min must be less than
/// t_max`, and a range too narrow to draw is `the t range is too narrow`.
fn typed_range(
    state: &AppState,
    t_min: &Option<String>,
    t_max: &Option<String>,
    angle: Angle,
) -> Result<Option<(Expr, Expr)>, String> {
    if t_min.is_none() && t_max.is_none() {
        return Ok(None);
    }
    let ctx = state.session.parse_context();
    let min = range_bound(t_min.as_deref().unwrap_or("-pi"), "t_min", &ctx, angle)?;
    let max = range_bound(t_max.as_deref().unwrap_or("pi"), "t_max", &ctx, angle)?;
    if min.1 >= max.1 {
        return Err("t_min must be less than t_max".to_owned());
    }
    if !drawable_range((min.1, max.1)) {
        return Err("the t range is too narrow".to_owned());
    }
    Ok(Some((min.0, max.0)))
}

/// One side of a plot's parameter range: `text` parsed with `ctx` and evaluated as a constant
/// in `angle`, as [`parse_bound`] does for a form field; a failure is `name: <message>`.
fn range_bound(
    text: &str,
    name: &str,
    ctx: &ParseContext,
    angle: Angle,
) -> Result<(Expr, f64), String> {
    parse_bound(Lang::En, text, ctx, angle).map_err(|message| format!("{name}: {message}"))
}

/// One plot target of a typed text: the curve to add, without its source entry, and the same
/// curve compiled for sampling.
struct CompiledTarget {
    /// The curve to add; the caller sets its source.
    curve: Curve,
    /// The curve compiled.
    compiled: CompiledCurve,
}

/// The `plot` reply for a target the plotter refuses with `error`. The plot runs no engine
/// job, so what the engine evaluates asks for a `simplify` first; naming the node would show
/// `iterate`, which only the expansion of a definition writes.
fn plot_refusal(error: String) -> String {
    let engine_evaluated = error
        .strip_prefix("cannot plot ")
        .is_some_and(|name| is_calculus_function(name) || name == "iterate");
    if engine_evaluated {
        "cannot plot this as written; simplify it first and plot the result".to_owned()
    } else {
        error
    }
}

/// Every typed text of a `plot` request parsed, expanded and split into its plot targets, each
/// a curve compiled in `angle`. The definitions and declarations are the whole session's: an MCP
/// call takes the last one of a name. A parametric curve takes the parameter `range` and the dot
/// count `points`; the other kinds have neither. The parse context borrows the session, so
/// nothing may be appended before this returns; the first failure is the error. Each entry is
/// the text, its parsed expression and its compiled targets.
fn compile_targets(
    state: &AppState,
    exprs: &[String],
    range: &Option<(Expr, Expr)>,
    points: Option<u32>,
    angle: Angle,
) -> Result<Vec<(String, Expr, Vec<CompiledTarget>)>, String> {
    let scope = Scope::of(&state.session, None);
    let mut compiled = Vec::with_capacity(exprs.len());
    for text in exprs {
        let expr = parse_expr(state, text)?;
        let expanded = scope.env.expand(&expr).map_err(|error| error.to_string())?;
        let targets = plot_targets(&expanded).map_err(|error| plot_refusal(error.to_string()))?;
        let mut compiled_targets = Vec::with_capacity(targets.len());
        for target in targets {
            let kind = classify(&target).map_err(|error| error.to_string())?;
            let parametric = matches!(kind, CurveKind::Parametric { .. });
            let curve = Curve {
                domain: domain_of(&target, &kind, &scope.assumptions),
                expr: target,
                source: None,
                range: range.clone().filter(|_| parametric),
                discrete: points.filter(|_| parametric),
            };
            let compiled = compile_session_curve(&curve, angle)
                .map_err(|error| plot_refusal(error.to_string()))?;
            compiled_targets.push(CompiledTarget { curve, compiled });
        }
        compiled.push((text.clone(), expr, compiled_targets));
    }
    Ok(compiled)
}

/// The MCP `screenshot`: captures `target` and replies its PNG bytes. Headless there is no
/// window to capture, so only `plot` is answered — the session's curves, each classified,
/// compiled in the session's angle unit (a discrete one as its dot count), and sampled over
/// its parameter range and the session's plot view at
/// [`DEFAULT_SIZE`], rasterized by [`render_png`] with the view's grid flag. A curve that
/// fails to classify or compile is skipped, as the plot pane does; its colour follows its
/// position in the session, and the label stays empty because the PNG draws no legend.
/// `window` and `entries` reply an error pointing at the `entries` tool, and any other target
/// is unknown.
fn screenshot_reply(state: &AppState, target: &str, reply: &Sender<McpReply>) {
    match target {
        "plot" => {
            let plot_view = state.session.plot_view();
            let view = View {
                x: plot_view.x,
                y: plot_view.y,
            };
            let size = DEFAULT_SIZE;
            let angle = plot_angle(state.session.settings().angle_unit);
            let svg_curves = state
                .session
                .curves()
                .iter()
                .enumerate()
                .filter_map(|(index, curve)| {
                    let compiled = compile_session_curve(curve, angle).ok()?;
                    Some(SvgCurve {
                        polylines: compiled.sample(
                            param_range(curve.range.as_ref(), angle),
                            &view,
                            size,
                        ),
                        rgb: PALETTE[index % PALETTE.len()],
                        label: String::new(),
                        dots: compiled.style() == CurveStyle::Dots,
                        fills: compiled.fill(&view, size),
                        dashed: compiled.dashed(&view, size),
                    })
                })
                .collect::<Vec<_>>();
            match render_png(&svg_curves, &view, size, plot_view.grid) {
                Ok(bytes) => send(reply, McpReply::Image(bytes)),
                Err(error) => send(reply, McpReply::Text(Err(error))),
            }
        }
        "window" | "entries" => send(
            reply,
            McpReply::Text(Err(format!(
                "the headless server has no window, so \"{target}\" cannot be captured; \
                 use the entries tool for the session's text"
            ))),
        ),
        other => send(
            reply,
            McpReply::Text(Err(McpRequestKind::unknown_screenshot_target(other))),
        ),
    }
}

/// The reply `text` with the request's warning as its last line — `warning: <message>` — when
/// the request has one; the text unchanged otherwise. An error reply never carries the line, so
/// the caller applies this to the success text only.
pub(crate) fn with_warning(text: String, warning: Option<&str>) -> String {
    match warning {
        Some(warning) => format!("{text}\nwarning: {warning}"),
        None => text,
    }
}

/// Sends `message` on the request's reply channel; a closed channel (the requester is gone) is
/// ignored.
pub(crate) fn send(reply: &Sender<McpReply>, message: McpReply) {
    let _ = reply.send(message);
}

/// Parses `text` in the session's parse context; a descriptive parse-error message on failure.
fn parse_expr(state: &AppState, text: &str) -> Result<Expr, String> {
    let ctx = state.session.parse_context();
    parse(text, &ctx).map_err(|error| {
        let message = describe_parse_error(text, &error);
        // A call of a library function that is not loaded, or of several arguments whose name
        // is no function, may be why the text does not parse.
        with_warning(
            message,
            join_messages(crate::library::call_warnings(&ctx, text, None).hint).as_deref(),
        )
    })
}

/// The MCP error message of `error` on the input `text`: the error's own message with the
/// offending text quoted, then its suggestion, then — for the two common mistakes of writing
/// a command as input — a pointer at the right tool.
fn describe_parse_error(text: &str, error: &ParseError) -> String {
    let mut message = error.to_string();
    if !error.span.is_empty()
        && let Some(token) = text.get(error.span.clone())
        && !token.is_empty()
    {
        let _ = write!(message, " (`{token}`)");
    }
    if let Some(hint) = &error.hint {
        let _ = write!(message, ": {hint}");
    }
    if let Some(pointer) = tool_pointer(text, error) {
        let _ = write!(message, "{pointer}");
    }
    message
}

/// The command tools that are not expression functions, as `(typed name, tool name)` — a parse
/// error on a leading `name(` can point at the tool. `solve`, `factor` and `expand` are
/// expression functions, so they parse as calls and need no pointer. `approx` points at the
/// `approximate` tool.
const COMMAND_TOOLS: [(&str, &str); 3] = [
    ("simplify", "simplify"),
    ("approximate", "approximate"),
    ("approx", "approximate"),
];

/// The pointer at the right tool when `text` has one of the two common command-as-input
/// mistakes: a trailing `=` after an unexpected end is an Author guess, and a leading `name(`
/// of a command tool that is not an expression function means the tool was typed as input.
fn tool_pointer(text: &str, error: &ParseError) -> Option<String> {
    if error.kind == ParseErrorKind::UnexpectedEnd && text.trim_end().ends_with('=') {
        return Some(" — a trailing `=` is an Author guess; use the `append` tool".to_owned());
    }
    let (name, tool) = command_tool(text.trim_start())?;
    Some(format!(
        " — `{name}(…)` is not an expression function; use the `{tool}` tool"
    ))
}

/// The [`COMMAND_TOOLS`] entry that `text` starts with as a call `name(…)`, as `(typed name,
/// tool name)`.
fn command_tool(text: &str) -> Option<(&'static str, &'static str)> {
    COMMAND_TOOLS.into_iter().find(|(name, _)| {
        text.strip_prefix(*name)
            .is_some_and(|rest| rest.starts_with('('))
    })
}

/// The `#n` entry references of the input `text`: every `EntryRef` token resolved to its
/// entry's id through the session, skipping the ones whose position resolves to no entry and
/// deduplicated in first-appearance order — the entries an MCP run's results record as their
/// provenance inputs, so `steps` can name them. A text that does not lex gives none (`apply`
/// parses the same text first, so that does not happen there).
fn entry_refs(state: &AppState, text: &str) -> Vec<EntryId> {
    let Ok(tokens) = lex(text, RADIX_TEN) else {
        return Vec::new();
    };
    let mut refs = Vec::new();
    for token in &tokens {
        if let TokenKind::EntryRef(n) = token.kind
            && let Some(entry) = state.session.by_position(n)
            && !refs.contains(&entry.id)
        {
            refs.push(entry.id);
        }
    }
    refs
}

/// The variable names given as strings, as the engine's names.
fn names(vars: &[String]) -> Vec<Name> {
    vars.iter().map(|var| unknown_name(var)).collect()
}

/// The name an argument that names a variable stands for: a lone Greek letter is the name typed
/// expressions read it as.
fn unknown_name(var: &str) -> Name {
    Name::new(greek_letter_name(var).unwrap_or(var))
}

/// The factor `amount` word as a [`FactorAmount`]; the shared parser in [`run`] (anything
/// unrecognized is the default Rational).
fn factor_amount(amount: Option<&str>) -> FactorAmount {
    run::factor_amount(amount)
}

/// One entry's line from its id, for a reply after an append: the `#n: <body>` line of the entry
/// at the id's current position, or `#?` when the id is not in the session any more.
pub(crate) fn entry_line(state: &AppState, id: EntryId) -> String {
    let (Some(position), Some(entry)) = (state.session.position_of(id), state.session.get(id))
    else {
        return "#?".to_owned();
    };
    entry_text(&state.session, position, entry)
}

/// The entries list of the MCP `entries` request and of the undo/redo replies: one `#n: …`
/// line per entry, joined by newlines.
fn entries_text(state: &AppState) -> String {
    entries_lines(state).join("\n")
}

/// The entries as their `#n: …` lines, one per entry: the lines of the MCP `entries`
/// request joined, and the `acas://entries` resource's JSON array items.
fn entries_lines(state: &AppState) -> Vec<String> {
    state
        .session
        .entries()
        .iter()
        .enumerate()
        .map(|(index, entry)| entry_text(&state.session, index + 1, entry))
        .collect()
}

/// One entry's `#n: <body>` line, with ` (typed: <input>)` appended when it was typed: the
/// canonical text of an expression, a comment's text as [`comment_typed`] reads it through the
/// session — its links as the entries' current positions.
fn entry_text(session: &Session, n: usize, entry: &Entry) -> String {
    let body = match &entry.body {
        Body::Expr(expr) => print_canonical(expr),
        Body::Comment(text) => comment_typed(text, session),
    };
    match &entry.input {
        Some(input) => format!("#{n}: {body} (typed: {input})"),
        None => format!("#{n}: {body}"),
    }
}
