//! Conversions between typed lists and symplex matrices: they keep a vector's shape and refuse
//! nested lists.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{matrix as matrix_node, vector as vector_node};
use acas_expr::{Expr, Head};
use acas_i18n::Text;
use num_bigint::BigInt;
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::matrix::Matrix;

use super::{is_matrix, shape_dims};
use crate::context::{all_names, declared_context, from_ex, math, to_ex};
use crate::ops::lists::reduce_number;

/// How a message names the shape of a vector or matrix; `None` for a scalar.
pub(crate) fn shape_name(expr: &Expr) -> Option<Text> {
    let (is_vector, nrows, ncols) = shape_dims(expr)?;
    Some(shape_name_of(is_vector, nrows, ncols))
}

/// How a message names the shape of a converted vector or matrix, whose dimensions the
/// conversion already decided: a vector is one row, so its length is its column count.
pub(crate) fn shape_name_of(is_vector: bool, nrows: usize, ncols: usize) -> Text {
    if is_vector {
        let length = ncols;
        text!("msg-engine-shape-vector", "vector of {length}", length)
    } else {
        Text::plain(format!("{nrows}x{ncols}"))
    }
}

/// The shape of a vector or matrix as a noun phrase with its article — `a vector of 3`,
/// `a 2x2 matrix` — the form a message names an operand's shape with; `None` for a scalar.
/// The article and the word `matrix` sit in the phrase's own message, since their place
/// around the shape differs between languages.
pub(super) fn shape_phrase(expr: &Expr) -> Option<Text> {
    let (is_vector, nrows, ncols) = shape_dims(expr)?;
    Some(shape_phrase_of(is_vector, nrows, ncols))
}

/// The shape of a converted vector or matrix as a noun phrase with its article (see
/// [`shape_phrase`]), built from the dimensions the conversion decided.
pub(super) fn shape_phrase_of(is_vector: bool, nrows: usize, ncols: usize) -> Text {
    let shape = shape_name_of(is_vector, nrows, ncols);
    if is_vector {
        Text::new("msg-engine-a-vector-shape", format!("a {shape}")).arg("shape", shape)
    } else {
        Text::new("msg-engine-a-matrix-shape", format!("a {shape} matrix")).arg("shape", shape)
    }
}

/// Whether the square matrix `m` is known to be singular: its determinant reduces to zero. A
/// determinant that does not decide — an entry still waiting for a substitution — is not known
/// singular.
pub(crate) fn known_singular(m: &Matrix) -> bool {
    let Ok(det) = m.det() else {
        return false;
    };
    det.simplify().is_zero() == Some(true)
}

/// A fresh context with `arg`'s free variables declared (see [`declared_context`]), and the
/// vector or matrix `arg` converted in it, with whether `arg` was a vector.
pub(crate) fn matrix_arg(
    arg: &Expr,
    settings: &EvalSettings,
) -> Result<(Context, Matrix, bool), EngineError> {
    let ctx = declared_context(arg, settings)?;
    let (m, is_vector) = to_matrix(&ctx, arg)?;
    Ok((ctx, m, is_vector))
}

/// The square matrix operand of `op`: a vector (a one-row matrix is not square as typed) or a
/// rectangular matrix is a math error naming `op`. The shape is refused here because symplex's
/// own error names an internal operation.
pub(super) fn square_matrix(
    arg: &Expr,
    settings: &EvalSettings,
    op: &str,
) -> Result<Matrix, EngineError> {
    let (_, m, is_vector) = matrix_arg(arg, settings)?;
    if is_vector {
        return Err(EngineError::Math(text!(
            "msg-engine-square-vector",
            "{op}: requires a square matrix, got a vector",
            op
        )));
    }
    let (nrows, ncols) = m.shape();
    if nrows != ncols {
        return Err(EngineError::Math(text!(
            "msg-engine-square-shape",
            "{op}: requires a square matrix, got {nrows}×{ncols}",
            op,
            nrows,
            ncols
        )));
    }
    Ok(m)
}

/// A `Vector` or `Matrix` node as a symplex matrix in `ctx`, with whether it was a vector.
pub(super) fn to_matrix(ctx: &Context, expr: &Expr) -> Result<(Matrix, bool), EngineError> {
    match expr {
        Expr::Node(Head::Vector, items) => Ok((row_matrix(ctx, items)?, true)),
        Expr::Node(Head::Matrix, rows) => {
            let mut converted = Vec::with_capacity(rows.len());
            for row in rows {
                let Expr::Node(Head::Vector, items) = row else {
                    return Err(EngineError::Internal(
                        "a matrix row is not a vector".to_owned(),
                    ));
                };
                converted.push(entry_exprs(ctx, items)?);
            }
            Ok((Matrix::new(converted).map_err(math)?, false))
        }
        _ => Err(EngineError::Internal(
            "not a vector or matrix node".to_owned(),
        )),
    }
}

/// A vector's entries as one row of a symplex matrix.
pub(super) fn row_matrix(ctx: &Context, items: &[Expr]) -> Result<Matrix, EngineError> {
    Matrix::new(vec![entry_exprs(ctx, items)?]).map_err(math)
}

/// A vector's entries as one column of a symplex matrix.
pub(super) fn column_matrix(ctx: &Context, items: &[Expr]) -> Result<Matrix, EngineError> {
    let column = entry_exprs(ctx, items)?
        .into_iter()
        .map(|entry| vec![entry])
        .collect();
    Matrix::new(column).map_err(math)
}

/// The entries of a vector as symplex values.
fn entry_exprs(ctx: &Context, items: &[Expr]) -> Result<Vec<Ex>, EngineError> {
    refuse_nested_lists(items)?;
    items.iter().map(|item| to_ex(ctx, item)).collect()
}

/// Refuses a list among `items`, the entries of a vector or the cells of a matrix row: the list
/// holding it has no matrix form.
pub(super) fn refuse_nested_lists(items: &[Expr]) -> Result<(), EngineError> {
    if items.iter().any(is_matrix) {
        return Err(EngineError::Math(text!(
            "msg-engine-not-matrix",
            "not a matrix: every row must be a list of the same length, holding numbers or \
             expressions"
        )));
    }
    Ok(())
}

/// A symplex matrix result back to our AST: a single row or column that came from vectors is
/// a `Vector` node, anything else a `Matrix` node. The entries are converted with
/// [`from_ex`]; Simplify's entry-by-entry pass presents them.
pub(super) fn from_matrix(m: &Matrix, from_vector: bool) -> Result<Expr, EngineError> {
    let (nrows, ncols) = m.shape();
    if from_vector && (nrows == 1 || ncols == 1) {
        // One flat iteration over the single row or column.
        let len = if nrows == 1 { ncols } else { nrows };
        let items = (0..len)
            .map(|k| from_ex(if nrows == 1 { m.get(0, k) } else { m.get(k, 0) }))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(vector_node(items))
    } else {
        let mut rows = Vec::with_capacity(nrows);
        for i in 0..nrows {
            let items = (0..ncols)
                .map(|j| from_ex(m.get(i, j)))
                .collect::<Result<Vec<_>, _>>()?;
            rows.push(items);
        }
        Ok(matrix_node(rows))
    }
}

/// The 0-based position of a 1-based index into `n` slots, when the index reduces to an
/// integer in `1..=n`; `None` for anything else, so the call stays as typed.
pub(super) fn index_position(expr: &Expr, n: usize, settings: &EvalSettings) -> Option<usize> {
    let index = usize::try_from(&integer_arg(expr, settings)?).ok()?;
    let index = index.checked_sub(1)?;
    (index < n).then_some(index)
}

/// The integer value of a matrix exponent: an `Int`, an integer `Rational`, or a `Neg` of one.
pub(crate) fn integer_value(expr: &Expr) -> Option<BigInt> {
    match expr {
        Expr::Int(n) => Some(n.clone()),
        Expr::Rational(q) if q.is_integer() => Some(q.numer().clone()),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [inner] => integer_value(inner).map(|n| -n),
            _ => None,
        },
        _ => None,
    }
}

/// The integer value of an index or size argument of a vector or matrix call: no variable
/// anywhere (a constant such as `pi` is none, see [`all_names`]), and the argument reduces to
/// an exact integer (see [`reduce_number`], which reads a literal and otherwise simplifies, so
/// `2^10` reads as 1024). `None` for anything else, so the call stays as typed.
pub(super) fn integer_arg(expr: &Expr, settings: &EvalSettings) -> Option<BigInt> {
    if !all_names(expr).is_empty() {
        return None;
    }
    let value = reduce_number(expr, settings)?;
    value.is_integer().then(|| value.numer().clone())
}
