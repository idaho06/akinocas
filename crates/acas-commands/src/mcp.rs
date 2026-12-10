//! Requests from the MCP server (`akinocas --mcp` with a window): the app drains them as
//! [`Action::Mcp`](crate::Action::Mcp) each frame and answers on the request's reply channel, so
//! the whole path lives in egui-free `update()` and is unit-tested.

use std::sync::{Arc, mpsc::Sender};

use acas_engine::{EngineOp, EngineResponse};

/// The reply channel of an [`McpRequest`]. The `Arc` keeps the request `Clone`; equality ignores
/// the channel (two requests with different channels are the same request).
#[derive(Clone, Debug)]
pub struct ReplyTx(pub Arc<Sender<McpReply>>);

impl PartialEq for ReplyTx {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// What the MCP server asks of the app state.
#[derive(Clone, Debug, PartialEq)]
pub enum McpRequestKind {
    /// Run an engine operation and append the results as entries; the response goes to the
    /// reply channel when the job answers.
    RunOp {
        /// The operation.
        op: EngineOp,
        /// The tool's name, recorded in the results' provenance.
        command: String,
        /// The job's time limit in milliseconds.
        time_limit_ms: u64,
    },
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
    /// Add `expr` as a plot curve, when it is plottable; the reply is the 1-based curve index.
    PlotAdd {
        /// The expression, in input syntax.
        expr: String,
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
    /// A plotted curve's 1-based index, or why the expression is not plottable.
    Plot(Result<usize, String>),
}

/// Applies an [`McpRequest`] in `update()`: mutates `state`, starts jobs as effects, and sends
/// the reply (immediately, or when the started job answers).
pub(crate) fn apply(
    state: &mut crate::AppState,
    registry: &crate::Registry,
    request: McpRequest,
) -> Vec<crate::Effect> {
    let _ = (state, registry, request);
    todo!()
}
