//! Requests from the MCP server (`akinocas --mcp` with a window): the app drains them as
//! [`Action::Mcp`](crate::Action::Mcp) each frame and answers on the request's reply channel, so
//! the whole path lives in egui-free `update()` and is unit-tested.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, mpsc::Sender};

use acas_engine::{EngineOp, EngineResponse};
use acas_expr::parser::parse;
use acas_expr::{Expr, build, print_canonical, substitute};
use acas_plot::CurveKind;
use acas_session::{Body, Curve, Entry, EntryId, Provenance, Session};

use crate::env::env_from;
use crate::{AppState, Effect, Registry, plot_angle, run};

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
    state: &mut AppState,
    _registry: &Registry,
    request: McpRequest,
) -> Vec<Effect> {
    let reply = (*request.reply.0).clone();
    match request.kind {
        McpRequestKind::RunOp {
            op,
            command,
            time_limit_ms,
        } => run::start_mcp(state, op, &command, time_limit_ms, reply),
        kind => {
            answer(state, kind, &reply);
            Vec::new()
        }
    }
}

/// Applies a request that answers at once — every kind but `RunOp`, which [`apply`] routes to
/// [`run::start_mcp`] because its reply goes out when the started job answers: mutates `state`
/// and sends the reply on `reply`.
fn answer(state: &mut AppState, kind: McpRequestKind, reply: &Sender<McpReply>) {
    match kind {
        // Started as a job in `apply`; its reply goes out in `run::engine_done`.
        McpRequestKind::RunOp { .. } => {}
        McpRequestKind::Substitute { expr, pairs } => substitute_entry(state, &expr, &pairs, reply),
        McpRequestKind::Append { text } => append_typed(state, &text, reply),
        McpRequestKind::Define { lhs, rhs } => {
            append_typed(state, &format!("{lhs} := {rhs}"), reply)
        }
        McpRequestKind::Declare { name, domain } => declare(state, &name, &domain, reply),
        McpRequestKind::Entries => {
            let list = state
                .session
                .entries()
                .iter()
                .enumerate()
                .map(|(index, entry)| entry_text(index + 1, entry))
                .collect::<Vec<_>>()
                .join("\n");
            send(reply, McpReply::Text(Ok(list)));
        }
        McpRequestKind::Entry { n } => match state.session.by_position(n) {
            Some(entry) => send(reply, McpReply::Text(Ok(entry_text(n, entry)))),
            None => send(reply, McpReply::Text(Err(format!("no entry #{n}")))),
        },
        McpRequestKind::Reset => {
            state.session = Session::new();
            send(reply, McpReply::Text(Ok("session reset".to_owned())));
        }
        McpRequestKind::Save { path } => send(reply, McpReply::Text(save(state, &path))),
        McpRequestKind::Open { path } => send(reply, McpReply::Text(open(state, &path))),
        McpRequestKind::PlotAdd { expr } => send(reply, plot_add(state, &expr)),
    }
}

/// The MCP `substitute`: parses `expr` and every pair first — the parse context borrows the
/// session, so nothing is appended before all texts parse — then substitutes and appends the
/// result as a `substitute` command entry, replying its `#n` line; the first parse error is
/// the reply.
fn substitute_entry(
    state: &mut AppState,
    expr: &str,
    pairs: &[(String, String)],
    reply: &Sender<McpReply>,
) {
    let parsed = parse_expr(state, expr).and_then(|expr| {
        pairs
            .iter()
            .map(|(from, to)| Ok((parse_expr(state, from)?, parse_expr(state, to)?)))
            .collect::<Result<Vec<(Expr, Expr)>, String>>()
            .map(|pairs| (expr, pairs))
    });
    match parsed {
        Ok((expr, pairs)) => {
            let provenance = Provenance::Command {
                command: "substitute".to_owned(),
                inputs: Vec::new(),
                selection: None,
                args: BTreeMap::new(),
                settings: state.session.settings().clone(),
            };
            append_and_reply(state, substitute(&expr, &pairs), None, provenance, reply);
        }
        Err(error) => send(reply, McpReply::Text(Err(error))),
    }
}

/// The MCP `append` and `define`: parses `text` and appends it as an authored entry with `text`
/// as its input, replying the new entry's `#n` line — or the parse error.
fn append_typed(state: &mut AppState, text: &str, reply: &Sender<McpReply>) {
    match parse_expr(state, text) {
        Ok(expr) => append_and_reply(
            state,
            expr,
            Some(text.to_owned()),
            Provenance::Authored,
            reply,
        ),
        Err(error) => send(reply, McpReply::Text(Err(error))),
    }
}

/// The MCP `declare`: the sign domains are intervals of the real line, so they declare `real`
/// plus the interval; anything else replies an error listing what is accepted.
fn declare(state: &mut AppState, name: &str, domain: &str, reply: &Sender<McpReply>) {
    let domain = domain.to_lowercase();
    let expr = match domain.as_str() {
        "real" | "complex" | "integer" => build::declare(name, &domain, "all"),
        "positive" | "nonnegative" | "negative" | "nonpositive" => {
            build::declare(name, "real", &domain)
        }
        _ => {
            send(
                reply,
                McpReply::Text(Err(format!(
                    "unknown domain \"{domain}\": expected real, complex, integer, positive, nonnegative, negative or nonpositive"
                ))),
            );
            return;
        }
    };
    append_and_reply(state, expr, None, Provenance::Authored, reply);
}

/// Appends `expr` with `input` and `provenance` and replies the new entry's `#n` line.
fn append_and_reply(
    state: &mut AppState,
    expr: Expr,
    input: Option<String>,
    provenance: Provenance,
    reply: &Sender<McpReply>,
) {
    let id = state.session.append(expr, input, provenance);
    send(reply, McpReply::Text(Ok(entry_line(state, id))));
}

/// The MCP `save`: saves the session to `path`, replying `saved N entries to {path}` — or the
/// error.
fn save(state: &AppState, path: &str) -> Result<String, String> {
    match state.session.save_to(Path::new(path)) {
        Ok(()) => Ok(format!(
            "saved {} entries to {path}",
            state.session.entries().len()
        )),
        Err(error) => Err(error.to_string()),
    }
}

/// The MCP `open`: replaces the session with the file at `path`, replying
/// `opened {path}: N entries` — or the error. The file is read before the session is touched,
/// so a failure leaves it unchanged.
fn open(state: &mut AppState, path: &str) -> Result<String, String> {
    match Session::load_from(Path::new(path)) {
        Ok(session) => {
            let count = session.entries().len();
            state.session = session;
            Ok(format!("opened {path}: {count} entries"))
        }
        Err(error) => Err(error.to_string()),
    }
}

/// Sends `message` on the request's reply channel; a closed channel (the requester is gone) is
/// ignored.
fn send(reply: &Sender<McpReply>, message: McpReply) {
    let _ = reply.send(message);
}

/// Parses `text` in the session's parse context; the parse error's message on failure.
fn parse_expr(state: &AppState, text: &str) -> Result<Expr, String> {
    parse(text, &state.session.parse_context()).map_err(|error| error.to_string())
}

/// One entry's line from its id, for a reply after an append: the `#n: <body>` line of the entry
/// at the id's current position, or `#?` when the id is not in the session any more.
fn entry_line(state: &AppState, id: EntryId) -> String {
    let (Some(position), Some(entry)) = (state.session.position_of(id), state.session.get(id))
    else {
        return "#?".to_owned();
    };
    entry_text(position, entry)
}

/// One entry's `#n: <body>` line, with ` (typed: <input>)` appended when it was typed: the
/// canonical text of an expression, the text of a comment.
fn entry_text(n: usize, entry: &Entry) -> String {
    let body = match &entry.body {
        Body::Expr(expr) => print_canonical(expr),
        Body::Comment(text) => text.clone(),
    };
    match &entry.input {
        Some(input) => format!("#{n}: {body} (typed: {input})"),
        None => format!("#{n}: {body}"),
    }
}

/// An MCP `plot add`: parses `text`, expands the session's definitions, classifies and compiles
/// the curve, adds it and replies its 1-based index — or why it is not plottable. A parametric
/// curve needs a parameter range the request does not carry, so it is refused.
fn plot_add(state: &mut AppState, text: &str) -> McpReply {
    let expr = match parse_expr(state, text) {
        Ok(expr) => expr,
        Err(error) => return McpReply::Plot(Err(error)),
    };
    let expanded = match env_from(state.session.definitions()).expand(&expr) {
        Ok(expanded) => expanded,
        Err(error) => return McpReply::Plot(Err(error.to_string())),
    };
    let kind = match acas_plot::classify(&expanded) {
        Ok(kind) => kind,
        Err(error) => return McpReply::Plot(Err(error.to_string())),
    };
    if !matches!(kind, CurveKind::Explicit { .. }) {
        return McpReply::Plot(Err("parametric curves need a parameter range".to_owned()));
    }
    if let Err(error) =
        acas_plot::compile_curve(&kind, plot_angle(state.session.settings().angle_unit))
    {
        return McpReply::Plot(Err(error.to_string()));
    }
    state.session.add_curve(Curve {
        expr: expanded,
        source: None,
        range: None,
    });
    McpReply::Plot(Ok(state.session.curves().len()))
}
