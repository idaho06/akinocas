//! The innermost-first evaluation order. [`run_ordered`] walks a request's expression in
//! post-order and sends one request per node that is not a leaf, with the children's results
//! already in place. Invariants: every node request carries only the time left of the job's
//! limit, a node's single result replaces the node, and a failure after the tree has changed
//! returns the tree so far with a partial-result note — `Cancelled` always propagates as an
//! error.

use std::time::Instant;

use acas_expr::{Expr, Head, Name, free_variable_names};

use crate::{
    CancelToken, Engine, EngineError, EngineOp, EngineOutput, EngineRequest, EngineResponse,
    EvalOrder,
};

/// Runs `req` on `engine` in the order the request asks for. [`EvalOrder::Whole`] sends the
/// request unchanged. [`EvalOrder::InnermostFirst`] applies to Simplify and Expand on a
/// non-leaf expression whose root is not a definition: the expression is walked in post-order,
/// each node that is not a leaf is sent as its own request (children already replaced by their
/// results, `time_limit_ms` cut to the time left of one deadline), and the root's own response
/// is returned once it succeeds with exactly one result. When a node fails after at least one
/// result changed the tree, the tree so far is returned with a `…; partial result` note; before
/// any progress the error itself is returned.
pub fn run_ordered(
    engine: &mut impl Engine,
    req: &EngineRequest,
    cancel: &CancelToken,
) -> EngineResponse {
    if sends_whole(req) {
        return engine.run(req, cancel);
    }
    let start = Instant::now();
    let expand_with = expand_vars(req);
    let original = req.op.expr().clone();
    let mut tree = original.clone();
    let walked = walk(
        engine,
        req,
        &mut tree,
        start,
        expand_with.as_deref(),
        cancel,
    );
    match walked {
        Ok(response) => response,
        Err(failure) => {
            if matches!(&failure, WalkError::Error(EngineError::Cancelled)) {
                return Err(EngineError::Cancelled);
            }
            if tree == original {
                return Err(failure.into_error());
            }
            let reason = failure.reason();
            Ok(EngineOutput {
                results: vec![tree],
                note: Some(format!("{reason}; partial result")),
            })
        }
    }
}

/// Whether the request goes to the engine as one piece: the whole order, an operation that does
/// not compose, a leaf expression, or a definition at the root.
fn sends_whole(req: &EngineRequest) -> bool {
    if req.order == EvalOrder::Whole {
        return true;
    }
    if !matches!(req.op, EngineOp::Simplify { .. } | EngineOp::Expand { .. }) {
        return true;
    }
    match req.op.expr() {
        Expr::Node(Head::Define, _) => true,
        Expr::Node(_, _) => false,
        _ => true,
    }
}

/// The variables every node request of an Expand carries: when `vars` is empty and the root has
/// exactly one free variable, that variable, so a subtree is never expanded with respect to a
/// different variable than the whole expression.
fn expand_vars(req: &EngineRequest) -> Option<Vec<Name>> {
    if let EngineOp::Expand { expr, vars } = &req.op
        && vars.is_empty()
    {
        let free = free_variable_names(expr);
        if free.len() == 1
            && let Some(only) = free.into_iter().next()
        {
            return Some(vec![only.clone()]);
        }
    }
    None
}

/// Walks `root` in post-order, reducing its children and then sending the root itself; returns
/// the root's own response when it succeeds with exactly one result.
fn walk(
    engine: &mut impl Engine,
    req: &EngineRequest,
    root: &mut Expr,
    start: Instant,
    expand_with: Option<&[Name]>,
    cancel: &CancelToken,
) -> Result<EngineResponse, WalkError> {
    if let Expr::Node(_, children) = root {
        for child in children.iter_mut() {
            reduce(engine, req, child, start, expand_with, cancel)?;
        }
    }
    let response = send(engine, req, root.clone(), start, expand_with, cancel);
    single(&response)?;
    Ok(response)
}

/// Replaces `node` by the engine's result for it, after reducing its children. A leaf is left
/// alone and never sent.
fn reduce(
    engine: &mut impl Engine,
    req: &EngineRequest,
    node: &mut Expr,
    start: Instant,
    expand_with: Option<&[Name]>,
    cancel: &CancelToken,
) -> Result<(), WalkError> {
    if let Expr::Node(_, children) = node {
        for child in children.iter_mut() {
            reduce(engine, req, child, start, expand_with, cancel)?;
        }
        let response = send(engine, req, node.clone(), start, expand_with, cancel);
        *node = single(&response)?;
    }
    Ok(())
}

/// Sends one node as a request cloned from `req`, with only the time that is left.
fn send(
    engine: &mut impl Engine,
    req: &EngineRequest,
    node: Expr,
    start: Instant,
    expand_with: Option<&[Name]>,
    cancel: &CancelToken,
) -> EngineResponse {
    let mut sub = req.clone();
    *sub.op.expr_mut() = node;
    if let Some(vars) = expand_with
        && let EngineOp::Expand { vars: slot, .. } = &mut sub.op
    {
        *slot = vars.to_vec();
    }
    sub.time_limit_ms = remaining_ms(req.time_limit_ms, start);
    engine.run(&sub, cancel)
}

/// The one result a node response must hold, or why it cannot replace the node.
fn single(response: &EngineResponse) -> Result<Expr, WalkError> {
    match response {
        Ok(EngineOutput { results, .. }) => match results.as_slice() {
            [one] => Ok(one.clone()),
            many => Err(WalkError::Count(many.len())),
        },
        Err(error) => Err(WalkError::Error(error.clone())),
    }
}

/// The milliseconds left of a `limit_ms` deadline started at `start`, saturating at 0.
fn remaining_ms(limit_ms: u64, start: Instant) -> u64 {
    let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    limit_ms.saturating_sub(elapsed_ms)
}

/// Why a node's response cannot replace it.
enum WalkError {
    /// The engine answered with an error.
    Error(EngineError),
    /// The engine answered Ok with a number of results other than one.
    Count(usize),
}

impl WalkError {
    /// The error to return when the walk made no progress.
    fn into_error(self) -> EngineError {
        match self {
            WalkError::Error(error) => error,
            WalkError::Count(count) => EngineError::Internal(format!(
                "the engine gave {count} results for a sub-expression"
            )),
        }
    }

    /// The reason a partial-result note names.
    fn reason(&self) -> String {
        match self {
            WalkError::Error(EngineError::Timeout) => "time limit reached".to_string(),
            WalkError::Error(error) => error.to_string(),
            WalkError::Count(count) => {
                format!("the engine gave {count} results for a sub-expression")
            }
        }
    }
}
