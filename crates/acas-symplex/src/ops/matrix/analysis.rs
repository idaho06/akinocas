//! The matrix functions of a square matrix: `exp`, `ln` and `sqrt`, through symplex's
//! [`Matrix::matrix_exp`](symplex::matrix::Matrix::matrix_exp),
//! [`Matrix::matrix_log`](symplex::matrix::Matrix::matrix_log) and
//! [`Matrix::matrix_sqrt`](symplex::matrix::Matrix::matrix_sqrt).
//!
//! The matrix pass calls [`eval`], which answers the exact result and leaves the call as typed
//! when symplex refuses — a singular matrix has no logarithm, a nilpotent Jordan block no square
//! root — or when the result does not read (see [`super::readable`]) and the pass keeps calls
//! that are too long (see [`TooLong`]). Approximate runs the pass with no limit, since it values
//! the exact matrix element by element. A call that stays carries the reason as a warning: only
//! this evaluation knows whether symplex refused or its result is too long.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::Expr;
use acas_i18n::Text;
use symplex::matrix::Matrix;

use super::convert::{from_matrix, known_singular, matrix_arg};
use super::readable::{TooLong, readable};
use crate::context::{declared_context, free_names};

/// The matrix function of a square matrix.
#[derive(Clone, Copy)]
pub(crate) enum MatrixFunction {
    /// `exp(M)` and `e^M`: the matrix exponential.
    Exp,
    /// `ln(M)`: the principal matrix logarithm.
    Ln,
    /// `sqrt(M)` and `M^(1/2)`: the principal matrix square root.
    Sqrt,
}

/// The `function` of the square matrix `arg` as the answer to the call `node`: the exact
/// result, and the call as typed when symplex refuses it — a singular matrix has no logarithm,
/// a nilpotent Jordan block no square root — or when the result does not read (see [`readable`])
/// and `too_long` keeps the call (see [`TooLong`]). A result whose entries divide by a value
/// that can vanish carries the holds-where warning, as a definite integral's value does (see
/// [`holds_where`]); the values are never wrapped in a `piecewise`. A call that stays says why
/// in `warnings`.
pub(super) fn eval(
    function: MatrixFunction,
    node: &Expr,
    arg: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Result<Expr, EngineError> {
    let (_, m, _) = matrix_arg(arg, settings)?;
    let Some(result) = evaluate(function, &m) else {
        warnings.push(refusal(function, &m));
        return Ok(node.clone());
    };
    Ok(answer(result, node, arg, settings, warnings, too_long))
}

/// The exact matrix `result` as the answer to `node`, whose matrix argument is `arg`: the call as
/// typed, with a warning, when the result does not read (see [`readable`]) and `too_long` keeps
/// the call; else the result, with the holds-where warning it needs (see [`holds_where`]).
pub(super) fn answer(
    result: Expr,
    node: &Expr,
    arg: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Expr {
    if too_long == TooLong::KeepCall && !readable(&result) {
        warnings.push(too_long_warning(&result));
        return node.clone();
    }
    warnings.extend(holds_where(&result, arg, settings));
    result
}

/// The warning of an exact matrix answer too long to read. It points to Approximate only when
/// the answer holds no name: with one, there are no numbers to give.
fn too_long_warning(result: &Expr) -> Text {
    if free_names(result).is_empty() {
        text!(
            "msg-engine-matrix-too-long",
            "the exact matrix is too long to read; Approximate gives its numbers"
        )
    } else {
        text!(
            "msg-engine-matrix-too-long-names",
            "the exact matrix is too long to read"
        )
    }
}

/// Why symplex gives no `function` of the square matrix `arg`.
fn refusal(function: MatrixFunction, m: &Matrix) -> Text {
    match function {
        MatrixFunction::Exp => text!(
            "msg-engine-no-exponential",
            "no exponential of this matrix was found"
        ),
        MatrixFunction::Ln if known_singular(m) => text!(
            "msg-engine-singular-log",
            "the matrix is singular, so it has no logarithm"
        ),
        MatrixFunction::Ln => text!(
            "msg-engine-no-logarithm",
            "no logarithm of this matrix was found"
        ),
        MatrixFunction::Sqrt => text!(
            "msg-engine-no-square-root",
            "no square root of this matrix was found"
        ),
    }
}

/// The exact `function` of the square matrix `m`, whose context carries the session's
/// declarations, each entry simplified: `None` when symplex refuses — a singular matrix has no
/// logarithm, a nilpotent Jordan block no square root — or the result does not convert back. No
/// readability limit applies here; the caller decides what a result too long to read does (see
/// [`TooLong`]).
fn evaluate(function: MatrixFunction, m: &Matrix) -> Option<Expr> {
    let result = match function {
        MatrixFunction::Exp => m.matrix_exp(),
        MatrixFunction::Ln => m.matrix_log(),
        MatrixFunction::Sqrt => m.matrix_sqrt(),
    };
    let result = result.ok()?.map(|entry| entry.simplify());
    from_matrix(&result, false).ok()
}

/// The warning the answer carries when an entry divides by a parameter that can vanish: the
/// factors that must not vanish, named as a definite integral's value names them (see
/// [`crate::ops::calculus::holds_where_warning`]). Every free name of the result is a
/// parameter of the answer, and a factor the argument shows by itself is left out.
fn holds_where(result: &Expr, arg: &Expr, settings: &EvalSettings) -> Option<Text> {
    // Without a name there is no parameter to condition on, and the analysis walks the result.
    if free_names(result).is_empty() {
        return None;
    }
    let ctx = declared_context(result, settings).ok()?;
    let on_parameters = |factor: &Expr| !free_names(factor).is_empty();
    crate::ops::calculus::holds_where_warning(result, arg, &on_parameters, &ctx, settings)
}
