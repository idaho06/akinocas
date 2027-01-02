//! Vector and matrix arithmetic keeps shape information while symplex evaluates the entries.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::names::{PIECEWISE_FUNCTION, ROOT_OF};
use acas_expr::{Expr, Head};
use acas_i18n::Text;
use num_bigint::{BigInt, Sign};
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::matrix::Matrix;

use super::analysis::{holds_where, too_long_warning};
use super::convert::{
    column_matrix, from_matrix, integer_value, matrix_arg, row_matrix, shape_phrase,
    shape_phrase_of, to_matrix,
};
use super::readable::readable;
use super::{TooLong, is_matrix, negated_matrix};
use crate::context::{declared_context, from_ex, math, to_ex};
use crate::ops::declared::positive_integer_for;

/// The math error of an operation on two operands whose shapes do not fit: both shapes are
/// named as typed, with their article. The shapes are known here, before symplex runs, so the
/// refusal says what happened instead of symplex's internal error.
fn shape_refusal(
    id: &'static str,
    left: &Expr,
    right: &Expr,
    english: impl FnOnce(&Text, &Text) -> String,
) -> EngineError {
    let (Some(left), Some(right)) = (shape_phrase(left), shape_phrase(right)) else {
        return EngineError::Internal("a matrix operand without a shape".to_owned());
    };
    EngineError::Math(
        Text::new(id, english(&left, &right))
            .arg("left", left)
            .arg("right", right),
    )
}

/// The error of a product whose operands' shapes do not fit.
fn cannot_multiply(left: &Expr, right: &Expr) -> EngineError {
    shape_refusal("msg-engine-multiply-shapes", left, right, |l, r| {
        format!("cannot multiply {l} by {r}")
    })
}

/// The error of a sum whose operands' shapes do not fit.
fn cannot_add(left: &Expr, right: &Expr) -> EngineError {
    shape_refusal("msg-engine-add-shapes", left, right, |l, r| {
        format!("cannot add {l} and {r}")
    })
}

/// The error of a positive integer power of a vector or a non-square matrix, naming the shape
/// the caller's conversion decided.
fn power_needs_square(shape: Text) -> EngineError {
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
    let mut acc: Option<Matrix> = None;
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
            None => m,
            Some(a) => {
                if a.shape() != m.shape() {
                    // Every earlier operand was a matrix, so the first child is the sum's
                    // start, whose typed shape names it in the error.
                    let first = negated_matrix(&children[0]).unwrap_or(&children[0]);
                    return Err(cannot_add(first, operand));
                }
                a.add(&m).map_err(math)?
            }
        });
    }
    let m = acc.ok_or_else(|| EngineError::Internal("an Add without operands".to_owned()))?;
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
        acc = Some(combine(acc, operand, &sign, &ctx)?);
    }
    match acc {
        None => Ok(node.clone()),
        Some(Acc::Scalar(s)) => from_ex(&s),
        Some(Acc::Mat(m, from_vector, _)) => from_matrix(&m, from_vector),
    }
}

/// Folds one `Mul` operand, scaled by `sign`, into the running product `acc`.
fn combine<'a>(
    acc: Option<Acc<'a>>,
    operand: &'a Expr,
    sign: &Ex,
    ctx: &Context,
) -> Result<Acc<'a>, EngineError> {
    match operand {
        Expr::Node(Head::Vector, items) => {
            let row = row_matrix(ctx, items)?.scale(sign);
            Ok(match acc {
                None => Acc::Mat(row, true, operand),
                Some(Acc::Scalar(s)) => Acc::Mat(row.scale(&s), true, operand),
                Some(Acc::Mat(a, was_vector, origin)) => {
                    let column = column_matrix(ctx, items)?.scale(sign);
                    let product = matmul_checked(&a, &column, origin, operand)?;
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
        node if is_matrix(node) => {
            let (m, _) = to_matrix(ctx, node)?;
            let m = m.scale(sign);
            Ok(match acc {
                None => Acc::Mat(m, false, node),
                Some(Acc::Scalar(s)) => Acc::Mat(m.scale(&s), false, node),
                Some(Acc::Mat(a, was_vector, origin)) => {
                    Acc::Mat(matmul_checked(&a, &m, origin, node)?, was_vector, origin)
                }
            })
        }
        scalar => {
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

/// The product of the running matrix `a` and the incoming `m`, refused when their shapes do
/// not fit: the refusal names both operands' typed shapes (see [`cannot_multiply`]).
fn matmul_checked(
    a: &Matrix,
    m: &Matrix,
    origin: &Expr,
    operand: &Expr,
) -> Result<Matrix, EngineError> {
    if a.shape().1 != m.shape().0 {
        return Err(cannot_multiply(origin, operand));
    }
    a.matmul(m).map_err(math)
}

// ---------------------------------------------------------------- Pow

/// `Pow` of a vector or matrix base with the exponent `exp`: a positive integer exponent `n`
/// is `powi(n)`, `0` the identity of the matrix's size, `-1` the inverse, a negative integer
/// `n` the inverse raised to `-n`. A positive or zero power of a vector or a non-square matrix
/// is a math error naming the shape (see [`power_needs_square`]) — a vector of one is a 1×1
/// matrix and keeps its power. A singular matrix has no inverse, so a negative power leaves
/// the node unchanged. A single name the session declares a positive integer gives the
/// symbolic power (see [`symbolic_power`]); any other exponent stays as typed — except, for a
/// square matrix, the exponent `1/2`, the matrix square root, and the base `e`, the matrix
/// exponential (see [`super::analysis`]), whose warnings go to `warnings` and whose results too
/// long to read keep the call as typed unless `too_long` stands them (see [`TooLong`]).
pub(super) fn eval_pow(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Result<Expr, EngineError> {
    // The caller checked the shape: `Pow[base, exp]`.
    let [base, exp] = children else {
        return Ok(node.clone());
    };
    let echo = || Ok(node.clone());
    // `e^M` and `M^(1/2)` are the matrix functions of a square matrix; any other form keeps
    // the rules below.
    if let Some((function, arg)) = super::analysis_call(node) {
        return super::analysis::eval(function, node, arg, settings, warnings, too_long);
    }
    let Some(n) = integer_value(exp) else {
        // No integer literal: a single name the session declares a positive integer gives
        // the symbolic power; any other exponent stays as typed, its base unconverted.
        let Expr::Sym(name) = exp else {
            return echo();
        };
        let name = name.as_str();
        if !positive_integer_for(settings, name) {
            return echo();
        }
        let Some(formula) = symbolic_power(base, name, settings)? else {
            return echo();
        };
        // The formula is an answer like a matrix function's: it can be too long to read,
        // and it can divide by a parameter.
        if too_long == TooLong::KeepCall && !readable(&formula) {
            warnings.push(too_long_warning(&formula));
            return echo();
        }
        warnings.extend(holds_where(&formula, base, settings));
        return Ok(formula);
    };
    // The exponent is an integer literal, so it has no free variables: declaring the base's
    // declares the node's.
    let (_, m, is_vector) = matrix_arg(base, settings)?;
    if n.sign() != Sign::Minus {
        // A non-negative exponent needs no inverse, so `0` is the identity of the size,
        // singular or not; a vector or a non-square matrix has no such power either.
        let Some(k) = u32::try_from(&n).ok() else {
            return echo();
        };
        let (nrows, ncols) = m.shape();
        if nrows != ncols {
            return Err(power_needs_square(shape_phrase_of(is_vector, nrows, ncols)));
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

/// The symbolic power `M^name` of a square matrix, `name` a name the session declares a
/// positive integer — the formula holds only for n >= 1, hence the declaration. symplex's
/// `matrix_pow_symbolic` runs in the base's context, which carries the session's
/// declarations, with the exponent a fresh symbol of that context: declared there, it would
/// decide values such as `0^n` that the formula must leave open. `None` — the caller keeps
/// the input — when symplex refuses (a non-square or nilpotent matrix) or the result holds
/// `nan`, a `piecewise` or a `RootOf`, values no closed form may show (see
/// [`holds_no_formula`]).
fn symbolic_power(
    base: &Expr,
    name: &str,
    settings: &EvalSettings,
) -> Result<Option<Expr>, EngineError> {
    let (ctx, m, is_vector) = matrix_arg(base, settings)?;
    let n = ctx.symbol(name);
    let Ok(result) = m.matrix_pow_symbolic(&n) else {
        return Ok(None);
    };
    let Ok(formula) = from_matrix(&result, is_vector) else {
        return Ok(None);
    };
    Ok((!holds_no_formula(&formula)).then_some(formula))
}

/// Whether `expr` holds a value no formula may show: `nan`, a `piecewise` — the call or the
/// opaque node a condition without a call form converts to — or a `RootOf`.
fn holds_no_formula(expr: &Expr) -> bool {
    expr.any(|node| match node {
        Expr::Sym(name) => name.as_str() == "nan",
        Expr::Node(Head::Fn(name), _) => {
            name.as_str() == PIECEWISE_FUNCTION || name.as_str() == ROOT_OF
        }
        Expr::Node(Head::Opaque(name), _) => name == "Piecewise",
        _ => false,
    })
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
