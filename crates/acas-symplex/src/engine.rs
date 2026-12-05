//! The symplex engine (implementation-plan P2.5; S1 §3, S6 §1).

use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineRequest, EngineResponse, Env,
};
use acas_expr::{Expr, Head};

use crate::{ConvertError, ops};

/// The symplex computer algebra engine.
///
/// Each request runs in a fresh symplex context. Our AST is converted with [`crate::to_tree`],
/// computed, converted back with [`crate::from_tree`] and shown with [`crate::present`].
#[derive(Debug, Default)]
pub struct SymplexEngine;

impl SymplexEngine {
    /// A new engine.
    pub fn new() -> Self {
        Self
    }
}

impl Engine for SymplexEngine {
    /// Expands the request's definitions in the operation's expression ([`Env::expand`]; a
    /// definition is not a command target), then dispatches the expanded operation to its
    /// module in [`ops`]. `Simplify` gives one result; a relation is simplified side by side
    /// and keeps the head the user typed (S6 §1). Every operation gets the request's settings;
    /// the cancel token is not used yet (the worker enforces the time limit). Conversion errors map to `Unsupported` (the engine cannot hold the
    /// input) and `Internal` (a malformed tree).
    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        let op = expand_op(&req.op, &req.env)?;
        let settings = &req.settings;
        match &op {
            EngineOp::Simplify { expr, options } => ops::simplify::run(expr, options, settings),
            EngineOp::Expand { expr, vars } => ops::expand::run(expr, vars, settings),
            EngineOp::Factor { expr, amount, vars } => {
                ops::factor::run(expr, *amount, vars, settings)
            }
            EngineOp::Approximate { expr, digits } => {
                ops::approximate::run(expr, *digits, settings)
            }
            EngineOp::Solve { expr, vars } => ops::solve::run(expr, vars, settings),
            EngineOp::Check(expr) => ops::check::run(expr, settings),
        }
    }

    /// The union of all eight operation modules' capabilities.
    fn capabilities(&self) -> Capabilities {
        let all = [
            ops::simplify::capabilities(),
            ops::expand::capabilities(),
            ops::factor::capabilities(),
            ops::approximate::capabilities(),
            ops::solve::capabilities(),
            ops::check::capabilities(),
            ops::calculus::capabilities(),
            ops::matrix::capabilities(),
        ];
        Capabilities(all.into_iter().flatten().collect())
    }
}

impl From<ConvertError> for EngineError {
    /// Maps a conversion error to an engine error: `Unsupported` stays `Unsupported` (the engine
    /// cannot hold the input), a malformed tree is `Internal` (a bug in our conversion).
    fn from(error: ConvertError) -> Self {
        match error {
            ConvertError::Unsupported(message) => EngineError::Unsupported(message),
            ConvertError::Malformed(message) => EngineError::Internal(message),
        }
    }
}

/// The operation with its expression expanded with `env`'s definitions ([`Env::expand`]).
fn expand_op(op: &EngineOp, env: &Env) -> Result<EngineOp, EngineError> {
    Ok(match op {
        EngineOp::Simplify { expr, options } => EngineOp::Simplify {
            expr: expand_expr(env, expr)?,
            options: *options,
        },
        EngineOp::Expand { expr, vars } => EngineOp::Expand {
            expr: expand_expr(env, expr)?,
            vars: vars.clone(),
        },
        EngineOp::Factor { expr, amount, vars } => EngineOp::Factor {
            expr: expand_expr(env, expr)?,
            amount: *amount,
            vars: vars.clone(),
        },
        EngineOp::Approximate { expr, digits } => EngineOp::Approximate {
            expr: expand_expr(env, expr)?,
            digits: *digits,
        },
        EngineOp::Solve { expr, vars } => EngineOp::Solve {
            expr: expand_expr(env, expr)?,
            vars: vars.clone(),
        },
        EngineOp::Check(expr) => EngineOp::Check(expand_expr(env, expr)?),
    })
}

/// `expr` expanded with `env`'s definitions; a definition at the top is not a command target.
fn expand_expr(env: &Env, expr: &Expr) -> Result<Expr, EngineError> {
    if matches!(expr, Expr::Node(Head::Define, _)) {
        return Err(EngineError::Unsupported(
            "a definition is not a command target".into(),
        ));
    }
    env.expand(expr)
}
