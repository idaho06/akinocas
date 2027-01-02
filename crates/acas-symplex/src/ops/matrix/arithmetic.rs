//! Vector and matrix arithmetic keeps shape information while symplex evaluates the entries.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::pow;
use acas_expr::{Expr, Head};
use acas_i18n::Text;
use num_bigint::{BigInt, Sign};
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::matrix::Matrix;

use super::convert::{
    column_matrix, from_matrix, integer_value, matrix_arg, row_matrix, to_matrix,
};
use super::{is_matrix, negated_matrix, shape_phrase};
use crate::context::{declared_context, from_ex, math, to_ex};

/// The math error of an operation on two operands whose shapes do not fit: both shapes are
/// named as typed, with their article. The shapes are known here, before symplex runs, so the
/// refusal says what happened instead of symplex's internal error.
fn shape_refusal(id: &'static str, english: String, left: Text, right: Text) -> EngineError {
    EngineError::Math(Text::new(id, english).arg("left", left).arg("right", right))
}

/// The error of a product whose operands' shapes do not fit.
fn cannot_multiply(left: &Expr, right: &Expr) -> EngineError {
    let (Some(left), Some(right)) = (shape_phrase(left), shape_phrase(right)) else {
        return EngineError::Internal("a matrix operand without a shape".to_owned());
    };
    let english = format!("cannot multiply {left} by {right}");
    shape_refusal("msg-engine-multiply-shapes", english, left, right)
}

/// The error of a sum whose operands' shapes do not fit.
fn cannot_add(left: &Expr, right: &Expr) -> EngineError {
    let (Some(left), Some(right)) = (shape_phrase(left), shape_phrase(right)) else {
        return EngineError::Internal("a matrix operand without a shape".to_owned());
    };
    let english = format!("cannot add {left} and {right}");
    shape_refusal("msg-engine-add-shapes", english, left, right)
}

/// The error of a positive integer power of a vector or a non-square matrix.
fn power_needs_square(base: &Expr) -> EngineError {
    let Some(shape) = shape_phrase(base) else {
        return EngineError::Internal("a matrix base without a shape".to_owned());
    };
    EngineError::Math(
        Text::new(
            "msg-engine-power-square",
            format!("a power needs a square matrix, not {shape}"),
        )
        .arg("shape", shape),
    )
}

// ---------------------------------------------------------------- Add

/// `Add` of matrix operands: same-shape matrices add entry by entry, a `Neg(M)` operand
/// subtracts. A sum mixing a matrix and a scalar is left unchanged. Operands whose shapes do
/// not fit are a math error naming both shapes (see [`cannot_add`]).
pub(super) fn eval_add(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let ctx = declared_context(node, settings)?;
    let minus_one = ctx.int(-1);
    // The running sum and the operand it started from, whose typed shape names it in an error.
    let mut acc: Option<(Matrix, &Expr)> = None;
    let mut any_vector = false;
    for child in children {
        let (operand, positive) = if let Some(inner) = negated_matrix(child) {
            (inner, false)
        } else if is_matrix(child) {
            (child, true)
        } else {
            // A scalar among the matrices: the sum stays as typed.
            return Ok(node.clone());
        };
        let (m, is_vector) = to_matrix(&ctx, operand)?;
        any_vector |= is_vector;
        // A `Neg(M)` operand is a subtraction: its matrix enters negated.
        let m = if positive { m } else { m.scale(&minus_one) };
        acc = Some(match acc {
            None => (m, operand),
            Some((a, first)) => {
                if a.shape() != m.shape() {
                    return Err(cannot_add(first, operand));
                }
                (a.add(&m).map_err(math)?, first)
            }
        });
    }
    let (m, _) = acc.ok_or_else(|| EngineError::Internal("an Add without operands".to_owned()))?;
    from_matrix(&m, any_vector)
}

// ---------------------------------------------------------------- Neg

/// `Neg` of a vector or matrix: every entry negated, the shape kept.
pub(super) fn eval_neg(child: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (ctx, m, is_vector) = matrix_arg(child, settings)?;
    from_matrix(&m.scale(&ctx.int(-1)), is_vector)
}

// ---------------------------------------------------------------- Mul

/// The running product of a `Mul`: a scalar, or a matrix with whether it came from a vector
/// and the operand it started from, whose typed shape names it in an error. A vector-flagged
/// matrix always has exactly one row: a vector is one row by default, and a matrix * vector
/// product is kept transposed to a row.
enum Acc<'a> {
    Scalar(Ex),
    Mat(Matrix, bool, &'a Expr),
}

/// One operand of a `Mul`, after a `Neg` wrapper is stripped: a vector node with its items, a
/// matrix node, or a scalar expression.
enum Operand<'a> {
    Vector(&'a Expr, &'a [Expr]),
    Matrix(&'a Expr),
    Scalar(&'a Expr),
}

/// `Mul` with a vector or matrix operand: the scalars are one scalar factor (a scale), the
/// matrix operands multiply left to right with `matmul`, in the typed order. A vector operand
/// is one row by default, a column when it stands to the right of a matrix (`M*v`), and
/// against another vector the dot product, a scalar (`v*w`). A matrix * vector product is
/// itself a vector (see [`Acc`]), so `M*v*w` is `(M*v)` dot `w`. Operands whose shapes do not
/// fit are a math error naming both shapes (see [`cannot_multiply`]).
pub(super) fn eval_mul(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let ctx = declared_context(node, settings)?;
    let mut acc: Option<Acc> = None;
    for child in children {
        // A negated matrix operand (the walk has normally negated it at its own node already).
        let (operand, negated) = if let Some(inner) = negated_matrix(child) {
            (inner, true)
        } else {
            (child, false)
        };
        let sign = if negated { ctx.int(-1) } else { ctx.one() };
        let operand = match operand {
            Expr::Node(Head::Vector, items) => Operand::Vector(operand, items),
            m if is_matrix(m) => Operand::Matrix(m),
            scalar => Operand::Scalar(scalar),
        };
        acc = Some(combine(acc, operand, &sign, &ctx)?);
    }
    match acc {
        None => Ok(node.clone()),
        Some(Acc::Scalar(s)) => from_ex(&s),
        Some(Acc::Mat(m, from_vector, _)) => from_matrix(&m, from_vector),
    }
}

/// Folds one classified `Mul` operand, scaled by `sign`, into the running product `acc`.
fn combine<'a>(
    acc: Option<Acc<'a>>,
    operand: Operand<'a>,
    sign: &Ex,
    ctx: &Context,
) -> Result<Acc<'a>, EngineError> {
    match operand {
        Operand::Vector(node, items) => {
            let row = row_matrix(ctx, items)?.scale(sign);
            Ok(match acc {
                None => Acc::Mat(row, true, node),
                Some(Acc::Scalar(s)) => Acc::Mat(row.scale(&s), true, node),
                Some(Acc::Mat(a, was_vector, origin)) => {
                    let column = column_matrix(ctx, items)?.scale(sign);
                    if a.shape().1 != column.shape().0 {
                        return Err(cannot_multiply(origin, node));
                    }
                    let product = a.matmul(&column).map_err(math)?;
                    if was_vector {
                        // vector * vector: the dot product, a scalar.
                        Acc::Scalar(product.get(0, 0).clone())
                    } else {
                        // matrix * vector: the product transposed to a row.
                        Acc::Mat(product.transpose(), true, origin)
                    }
                }
            })
        }
        Operand::Matrix(node) => {
            let (m, _) = to_matrix(ctx, node)?;
            let m = m.scale(sign);
            Ok(match acc {
                None => Acc::Mat(m, false, node),
                Some(Acc::Scalar(s)) => Acc::Mat(m.scale(&s), false, node),
                Some(Acc::Mat(a, was_vector, origin)) => {
                    if a.shape().1 != m.shape().0 {
                        return Err(cannot_multiply(origin, node));
                    }
                    Acc::Mat(a.matmul(&m).map_err(math)?, was_vector, origin)
                }
            })
        }
        Operand::Scalar(scalar) => {
            let scalar = to_ex(ctx, scalar)?;
            Ok(match acc {
                None => Acc::Scalar(scalar),
                Some(Acc::Scalar(s)) => Acc::Scalar(&s * &scalar),
                Some(Acc::Mat(m, was_vector, origin)) => {
                    Acc::Mat(m.scale(&scalar), was_vector, origin)
                }
            })
        }
    }
}

// ---------------------------------------------------------------- Pow

/// `Pow` of a vector or matrix base with the exponent `exp`: a positive integer exponent `n`
/// is `powi(n)`, `-1` the inverse, a negative integer `n` the inverse raised to `-n`. A
/// positive power of a vector or a non-square matrix is a math error naming the shape (see
/// [`power_needs_square`]) — a vector of one is a 1×1 matrix and keeps its power. A singular
/// matrix has no inverse, so the node is left unchanged; a non-integer or zero exponent stays
/// as typed.
pub(super) fn eval_pow(
    base: &Expr,
    exp: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // The node is `Pow[base, exp]` (the caller checked the shape), rebuilt for an echo.
    let echo = || Ok(pow(base.clone(), exp.clone()));
    let Some(n) = integer_value(exp) else {
        return echo();
    };
    if n.sign() == Sign::NoSign {
        return echo();
    }
    // The exponent is an integer literal, so it has no free variables: declaring the base's
    // declares the node's.
    let (_, m, is_vector) = matrix_arg(base, settings)?;
    if n.sign() == Sign::Plus {
        let Some(k) = u32::try_from(&n).ok() else {
            return echo();
        };
        let (nrows, ncols) = m.shape();
        if nrows != ncols {
            return Err(power_needs_square(base));
        }
        return from_matrix(&m.powi(k).map_err(math)?, is_vector);
    }
    // A negative exponent: the inverse, then the power of the magnitude.
    let Ok(inverse) = m.inv() else {
        // A singular matrix (or a non-square one) has no inverse: the input comes back.
        return echo();
    };
    let magnitude = -n;
    let Some(k) = u32::try_from(&magnitude).ok() else {
        return echo();
    };
    let result = if k == 1 {
        inverse
    } else {
        inverse.powi(k).map_err(math)?
    };
    from_matrix(&result, is_vector)
}

// ---------------------------------------------------------------- Div

/// `Div(n, M)` with a scalar numerator `n` and a matrix denominator `M`: `n * M^(-1)`, with the
/// same inverse as the power `-1` (see [`eval_pow`]) — for `n = 1` exactly the inverse matrix. A
/// singular or non-square matrix has no inverse, so the quotient stays as typed. A vector
/// denominator never reaches this function.
pub(super) fn eval_div(
    node: &Expr,
    numerator: &Expr,
    denominator: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // The numerator can carry free variables of its own, so the node's names are declared, not
    // the denominator's alone.
    let ctx = declared_context(node, settings)?;
    let n = to_ex(&ctx, numerator)?;
    let (m, _) = to_matrix(&ctx, denominator)?;
    let Ok(inverse) = m.inv() else {
        // A singular (or non-square) matrix has no inverse: the input comes back.
        return Ok(node.clone());
    };
    if matches!(numerator, Expr::Int(one) if one == &BigInt::from(1)) {
        from_matrix(&inverse, false)
    } else {
        from_matrix(&inverse.scale(&n), false)
    }
}

/// `Div(M, s)`, a vector or matrix over a scalar: every entry divided by it. A quotient by zero
/// stays as typed.
pub(super) fn eval_scaled_down(
    node: &Expr,
    list: &Expr,
    scalar: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let ctx = declared_context(node, settings)?;
    let scalar = to_ex(&ctx, scalar)?;
    if scalar.is_zero_structural() {
        return Ok(node.clone());
    }
    let (m, is_vector) = to_matrix(&ctx, list)?;
    from_matrix(&m.scale(&(&ctx.one() / &scalar)), is_vector)
}
