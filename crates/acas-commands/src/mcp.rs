//! Requests from the MCP server (`akinocas --mcp` with a window): the app drains them as
//! [`Action::Mcp`](crate::Action::Mcp) each frame and answers on the request's reply channel, so
//! the whole path lives in egui-free `update()` and is unit-tested.

use std::sync::{Arc, mpsc::Sender};

use acas_engine::EngineResponse;

use crate::{AppState, Effect, Registry};

/// The reply channel of an [`McpRequest`]. The `Arc` keeps the request `Clone`; equality ignores
/// the channel (two requests with different channels are the same request).
#[derive(Clone, Debug)]
pub struct ReplyTx(pub Arc<Sender<McpReply>>);

impl PartialEq for ReplyTx {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// The engine operation an MCP tool asks for, with its arguments in input syntax; `apply`
/// parses them with the session's context and builds the [`acas_engine::EngineOp`].
#[derive(Clone, Debug, PartialEq)]
pub enum McpOp {
    /// Simplify with the default options.
    Simplify,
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
    /// Approximate to `digits` digits.
    Approximate {
        /// The number of digits.
        digits: u32,
    },
    /// Solve in `vars` (empty means all).
    Solve {
        /// The variables, as names.
        vars: Vec<String>,
    },
    /// Check the relation.
    Check,
    /// The `order`-th derivative in `var`, simplified.
    Diff {
        /// The variable.
        var: String,
        /// The order.
        order: u32,
    },
    /// The integral in `var`, definite when both bounds are given, simplified.
    Integrate {
        /// The variable.
        var: String,
        /// The lower bound, in input syntax.
        lower: Option<String>,
        /// The upper bound, in input syntax.
        upper: Option<String>,
    },
    /// The limit in `var` at `at`, one-sided when `side` is `left`/`right`, simplified.
    Limit {
        /// The variable.
        var: String,
        /// The point, in input syntax.
        at: String,
        /// The side: `left` or `right`.
        side: Option<String>,
    },
    /// The Taylor polynomial in `var` at `at` to `degree`, simplified.
    Taylor {
        /// The variable.
        var: String,
        /// The point, in input syntax.
        at: String,
        /// The degree.
        degree: u32,
    },
}

/// What the MCP server asks of the app state.
#[derive(Clone, Debug, PartialEq)]
pub enum McpRequestKind {
    /// Run an engine operation on the parsed `expr` and append the results as entries; the
    /// response goes to the reply channel when the job answers.
    RunOp {
        /// The expression, in input syntax (`#n` works).
        expr: String,
        /// The operation to run.
        op: McpOp,
        /// The tool's name, recorded in the results' provenance.
        command: String,
        /// The job's time limit in milliseconds.
        time_limit_ms: u64,
    },
    /// Cancel the pending engine job, if any.
    CancelRun,
    /// Tree substitution, appended as an entry like an engine result.
    Substitute {
        /// The expression, in input syntax.
        expr: String,
        /// The `(from, to)` pairs, in input syntax.
        pairs: Vec<(String, String)>,
    },
    /// Parse `text` and append it as an authored entry.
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
    /// List the entries, one `#n: …` line each.
    Entries,
    /// One entry by its 1-based position.
    Entry {
        /// The 1-based position.
        n: usize,
    },
    /// Clear the session.
    Reset,
    /// Save the session to `path` (the caller checked the path policy).
    Save {
        /// The file path.
        path: String,
    },
    /// Replace the session with the file at `path` (the caller checked the path policy).
    Open {
        /// The file path.
        path: String,
    },
    /// Add `expr` as a plot curve, when it is plottable, and render it; the reply is the
    /// 1-based curve index and the SVG document.
    PlotAdd {
        /// The expression, in input syntax.
        expr: String,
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
    },
}

/// One request from the MCP server.
#[derive(Clone, Debug, PartialEq)]
pub struct McpRequest {
    /// What to do.
    pub kind: McpRequestKind,
    /// Where the answer goes.
    pub reply: ReplyTx,
}

/// The answer to an [`McpRequest`].
#[derive(Clone, Debug, PartialEq)]
pub enum McpReply {
    /// A text result, or the error message.
    Text(Result<String, String>),
    /// An engine response.
    Engine(EngineResponse),
    /// A plotted curve's 1-based index and its SVG document, or why it is not plottable.
    Plot(Result<(usize, String), String>),
}

/// Applies an [`McpRequest`] in `update()`: mutates `state`, starts jobs as effects, and sends
/// the reply (immediately, or when the started job answers).
pub(crate) fn apply(
    state: &mut AppState,
    _registry: &Registry,
    request: McpRequest,
) -> Vec<Effect> {
    let _ = (state, request);
    todo!()
}
