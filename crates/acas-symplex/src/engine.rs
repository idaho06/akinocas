//! The symplex engine.

use acas_engine::{
    CancelToken, Capabilities, Engine, EngineError, EngineOp, EngineOutput, EngineRequest,
    EngineResponse, Env, EvalSettings, Precision, SimplifyOptions,
};
use acas_expr::names::{reserved_bound_variable, reserved_variable_message};
use acas_expr::{Expr, Head};

use crate::context::resolve_units;
use crate::ops::lists::EvalMode;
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
    /// Expands the request's definitions in the operation's expressions ([`Env::expand`]; a
    /// definition is not a command target) — the expression itself and, for SolveGeneral with
    /// an interval, both limits (see [`prep_exprs`]) —, then resolves every `deg`/`rad` leaf
    /// of them to its value for the session angle unit (see `resolve_units`, so an expanded
    /// `a := 30*deg` carries no unit), then — except Solve, SolveGeneral and Check, which keep
    /// their expression — replaces every evaluable command form in the expression by its value
    /// (see `ops::lists`: the list generators, `iterate`, `iterates`, `solve`, `factor` and
    /// `expand`), so a bound such as `3*deg` is a number by then; for Simplify this first phase
    /// keeps a `factor` call outside every command argument as a call (see
    /// `EvalMode::DeferFactor`), so the Simplify that follows treats it as an unknown function
    /// and keeps its value, and a second phase after the Simplify evaluates what is left (see
    /// `evaluate_deferred`). Then — except Simplify, whose walk evaluates them (see
    /// `ops::simplify`) — every evaluable `mod`/`gcd`/`lcm`/`comb`/`perm` call in the
    /// expressions is replaced by its value (see `ops::integers`). The operation is dispatched
    /// to its module in `ops`. `Simplify` gives one result; a relation is simplified side by
    /// side and keeps the head the user typed. Every operation gets the request's settings; the
    /// cancel token is not used yet (the worker enforces the time limit). After a successful
    /// operation the definitions are expanded again in each result, the units resolve again,
    /// and a result that changed is simplified once more. Finally, unless the operation is
    /// Check or Approximate, the session's precision is applied to every result (see
    /// `ops::approximate::apply_precision`). Conversion errors map to `Unsupported` (the engine
    /// cannot hold the input) and `Internal` (a malformed tree).
    fn run(&mut self, req: &EngineRequest, _cancel: &CancelToken) -> EngineResponse {
        let op = expand_op(&req.op, &req.env)?;
        // A reserved constant as a binder's variable (`sum(i, i, 1, 3)` in a saved file or a GUI
        // form) is refused here, for every operation and anywhere in the tree.
        for expr in prep_exprs(&op) {
            if let Some(name) = reserved_bound_variable(expr) {
                return Err(EngineError::Unsupported(reserved_variable_message(name)));
            }
        }
        let settings = &req.settings;
        let op = resolve_units_op(op, settings);
        let op = evaluate_lists(op, settings)?;
        let op = evaluate_integers(op, settings);
        let output = match &op {
            EngineOp::Simplify { expr, options } => {
                evaluate_deferred(ops::simplify::run(expr, options, settings)?, settings)
            }
            EngineOp::Expand { expr, vars } => ops::expand::run(expr, vars, settings),
            EngineOp::Factor { expr, amount, vars } => {
                ops::factor::run(expr, *amount, vars, settings)
            }
            EngineOp::Approximate { expr, digits } => {
                ops::approximate::run(expr, *digits, settings)
            }
            EngineOp::Solve { expr, vars } => ops::solve::run(expr, vars, settings),
            EngineOp::SolveGeneral {
                expr,
                var,
                interval,
            } => ops::solve_general::run(expr, var.as_ref(), interval.as_ref(), settings),
            EngineOp::Check(expr) => ops::check::run(expr, settings),
        }?;
        let output = expand_results(output, &req.env, settings)?;
        // The precision pass of a successful Simplify, Expand, Factor, Solve or SolveGeneral;
        // Check and the Approximate command (which approximates to its own digits) are not
        // touched.
        if matches!(
            op,
            EngineOp::Simplify { .. }
                | EngineOp::Expand { .. }
                | EngineOp::Factor { .. }
                | EngineOp::Solve { .. }
                | EngineOp::SolveGeneral { .. }
        ) {
            ops::approximate::apply_precision(output, settings)
        } else {
            Ok(output)
        }
    }

    /// The union of all operation modules' capabilities.
    fn capabilities(&self) -> Capabilities {
        let all = [
            ops::simplify::capabilities(),
            ops::expand::capabilities(),
            ops::factor::capabilities(),
            ops::approximate::capabilities(),
            ops::solve::capabilities(),
            ops::solve_general::capabilities(),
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

/// The operation with every evaluable command form in its expression replaced by its value, for
/// the operations that work on an expression (Simplify, Expand, Factor, Approximate); Solve,
/// SolveGeneral and Check keep their expression as expanded. An Approximate request passes its
/// digits down (see [`EvalMode::Approx`]), so a count-less `iterates` compares its terms at
/// that precision. A Simplify request passes [`EvalMode::DeferFactor`] — or, under
/// `Precision::Approximate`, [`EvalMode::DeferFactorApprox`] with the request's
/// `precision_digits`, so a count-less
/// `iterates` compares its terms at that precision — so its first phase keeps a `factor` call
/// outside every command argument as a call and the Simplify that follows keeps its value (see
/// [`evaluate_deferred`]).
fn evaluate_lists(mut op: EngineOp, settings: &EvalSettings) -> Result<EngineOp, EngineError> {
    let mode = match &op {
        EngineOp::Approximate { digits, .. } => Some(EvalMode::Approx(*digits)),
        EngineOp::Simplify { .. } => Some(match settings.precision {
            Precision::Approximate => EvalMode::DeferFactorApprox(settings.precision_digits),
            Precision::Exact | Precision::Mixed => EvalMode::DeferFactor,
        }),
        EngineOp::Expand { .. } | EngineOp::Factor { .. } => Some(EvalMode::Exact),
        _ => None,
    };
    if let Some(mode) = mode {
        let expr = ops::lists::evaluate(op.expr(), settings, mode)?;
        *op.expr_mut() = expr;
    }
    Ok(op)
}

/// Simplify's second phase: the command calls the first phase kept (a `factor` call outside
/// every command argument, see [`EvalMode::DeferFactor`]) are evaluated in every result, a
/// relation result included; a form that cannot evaluate stays as it is. The value is final
/// and is not simplified again, so a factored form survives the Simplify.
fn evaluate_deferred(
    mut output: EngineOutput,
    settings: &EvalSettings,
) -> Result<EngineOutput, EngineError> {
    for result in &mut output.results {
        let evaluated = ops::lists::evaluate(result, settings, EvalMode::Exact)?;
        *result = evaluated;
    }
    Ok(output)
}

/// The operation with every evaluable `mod`/`gcd`/`lcm`/`comb`/`perm` call in its expressions
/// replaced by its value (see `ops::integers`), for every operation except Simplify — whose
/// walk already evaluates them (see `ops::simplify`) — so Expand, Factor, Approximate, Solve,
/// SolveGeneral and Check see the calls as numbers. An expression with no evaluable call is
/// left as it is.
fn evaluate_integers(mut op: EngineOp, settings: &EvalSettings) -> EngineOp {
    if !matches!(op, EngineOp::Simplify { .. }) {
        for expr in prep_exprs_mut(&mut op) {
            if let Some(evaluated) = ops::integers::evaluate(expr, settings) {
                *expr = evaluated;
            }
        }
    }
    op
}

/// The expressions of `op` the preparation steps process: the expression itself and, for
/// SolveGeneral with an interval, both limits — a definition such as `a := 2*pi` works in a
/// limit like in the equation.
fn prep_exprs(op: &EngineOp) -> Vec<&Expr> {
    match op {
        EngineOp::SolveGeneral {
            expr,
            interval: Some((lower, upper)),
            ..
        } => vec![expr, lower, upper],
        _ => vec![op.expr()],
    }
}

/// The same expressions as [`prep_exprs`], mutably.
fn prep_exprs_mut(op: &mut EngineOp) -> Vec<&mut Expr> {
    match op {
        EngineOp::SolveGeneral {
            expr,
            interval: Some((lower, upper)),
            ..
        } => vec![expr, lower, upper],
        _ => vec![op.expr_mut()],
    }
}

/// The operation with its expressions expanded with `env`'s definitions ([`Env::expand`]).
fn expand_op(op: &EngineOp, env: &Env) -> Result<EngineOp, EngineError> {
    let mut op = op.clone();
    for expr in prep_exprs_mut(&mut op) {
        *expr = expand_expr(env, expr)?;
    }
    Ok(op)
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

/// The operation with every `deg`/`rad` leaf of its expressions replaced by its value for the
/// session angle unit (see [`resolve_units`]): the engine boundary where the units resolve, so
/// no unit leaf reaches an operation.
fn resolve_units_op(mut op: EngineOp, settings: &EvalSettings) -> EngineOp {
    for expr in prep_exprs_mut(&mut op) {
        *expr = resolve_units(expr, settings).into_owned();
    }
    op
}

/// The second pass: after a successful operation, expands `env`'s definitions in each
/// result again, resolves the `deg`/`rad` leaves a definition's value can bring back (see
/// [`resolve_units`]), and simplifies a result that changed with the default options. With
/// `x := 3`, `Integral(x, x)` is computed as `x^2/2`, which expands to `3^2/2` and simplifies
/// to `9/2`. A result that did not change is kept as it is, and a changed result keeps its
/// expanded form when the simplification does not give exactly one result. The note and the
/// warning are kept as they were. With no definitions, `output` is returned unchanged.
fn expand_results(mut output: EngineOutput, env: &Env, settings: &EvalSettings) -> EngineResponse {
    if env.defs.is_empty() {
        return Ok(output);
    }
    let mut expanded = Vec::with_capacity(output.results.len());
    for result in std::mem::take(&mut output.results) {
        let def_expanded = env.expand(&result)?;
        let again = resolve_units(&def_expanded, settings);
        let result = if *again == result {
            again.into_owned()
        } else {
            let single = ops::simplify::run(&again, &SimplifyOptions::default(), settings)
                .ok()
                .and_then(|simplified| {
                    let mut iter = simplified.results.into_iter();
                    match (iter.next(), iter.next()) {
                        (Some(only), None) => Some(only),
                        _ => None,
                    }
                });
            single.unwrap_or_else(|| again.into_owned())
        };
        expanded.push(result);
    }
    output.results = expanded;
    Ok(output)
}
