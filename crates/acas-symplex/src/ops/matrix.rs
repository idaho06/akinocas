//! The matrix pass of Simplify's walk (`Matrix` and `Vector` nodes).
//!
//! Only a node with a vector or matrix operand is rewritten: `Add` (same-shape matrices sum,
//! a `Neg(M)` operand subtracts), `Neg` (every entry negated), `Mul` (scalars are a scalar
//! factor, the matrix operands multiply left to right in the typed order), `Div` (a scalar over
//! a matrix is the scalar times the inverse, so `1/M` is `M^(-1)`), `Pow` (a positive
//! integer exponent is `powi`, `-1` the inverse, a negative integer the inverse to a power)
//! and the matrix and vector function calls (see [`eval_call`]), plus the transpose ``M` ``
//! (`Head::Transpose`, the postfix backquote).
//! Everything else is returned unchanged. A vector is one row by default, but as the right
//! operand of a matrix product it is a column, and `vector * vector` is the dot product, a
//! scalar.
//!
//! A list-valued `piecewise` whose conditions decide is resolved to its selected value before
//! anything else, since its values are lists no symplex tree holds (see
//! [`super::piecewise::resolve_piecewise`]). A node that still holds a list where a scalar is
//! expected stays as typed (see [`holds_pending_list`]).

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{
    self, add, eq, int, matrix as matrix_node, mul, neg, pow, sym, vector as vector_node,
};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Head, Name, free_variable_names};
use num_bigint::{BigInt, Sign};
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::matrix::Matrix;

use crate::context::{all_names, declared_context, from_ex, math, to_ex};
use crate::ops::contains_empty_list;
use crate::ops::lists::reduce_number;

/// The error of an eigenvalue computation: a characteristic polynomial without all its roots in
/// closed form says so, since the general "no answer" of [`math`] tells the user nothing about
/// the matrix.
pub(crate) fn eigen_error(e: SymplexError) -> EngineError {
    if matches!(e, SymplexError::ComputationFailed { .. }) {
        return EngineError::Math(text!(
            "msg-engine-eigenvalues-missing",
            "not all of the eigenvalues can be found"
        ));
    }
    math(e)
}

/// The largest `n` an `identity_matrix(n)` call builds: the result has `n`² cells, so the cap
/// keeps the built matrix modest; a larger `n` stays as typed.
const MAX_IDENTITY_SIZE: u64 = 100;

/// Evaluates the vector and matrix arithmetic of `expr` in a fresh symplex context (the
/// children are already evaluated: Simplify's walk is bottom-up). A list-valued `piecewise`
/// whose conditions decide is first resolved to its selected value (see
/// [`super::piecewise::resolve_piecewise`]); a node holding a `piecewise` condition with an
/// undefined side stays as typed, since converting its entries would hand symplex a condition
/// between NaN sides, which it decides (see [`super::piecewise::holds_undefined`]). A node
/// without a vector or matrix operand — a matrix function of a symbol such as `det(A)`
/// included —, a sum mixing a matrix and a scalar, a non-integer matrix power, a quotient whose
/// numerator is not a scalar or whose denominator is not a matrix (a vector or matrix over a
/// scalar excepted, see [`eval_scaled_down`]), a singular matrix inverse, and a node still
/// holding a list where a scalar is expected (see [`holds_pending_list`]) stay unchanged; a
/// shape mismatch is a math error. A node holding the empty list `[]` anywhere also stays
/// unchanged: no symplex matrix has zero entries (see [`contains_empty_list`]). The vector and
/// matrix calls that fit their form are evaluated by [`eval_call`]. A list whose entries have
/// become rows of one length is the matrix they spell (see [`build::list`]).
pub(crate) fn eval(expr: Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    // The cheap test of the node's own shape comes first: looking for `[]` walks the subtree.
    if !may_evaluate(&expr) || contains_empty_list(&expr) {
        return Ok(expr);
    }
    // A node holding a `piecewise` condition with an undefined side stays as typed: converting
    // its entries would hand symplex the condition between NaN sides, which it decides (see
    // [`super::piecewise::holds_undefined`]).
    if super::piecewise::holds_undefined(&expr, settings) {
        return Ok(expr);
    }
    if let Expr::Node(head, args) = &expr
        && super::piecewise::is_piecewise_head(head)
        && super::piecewise::values_hold_list(args)
    {
        return super::piecewise::select(&expr, settings);
    }
    if holds_pending_list(&expr) {
        return Ok(expr);
    }
    if let Some(child) = negated_matrix(&expr) {
        return eval_neg(child, settings);
    }
    let expr = match expr {
        // `[[1, 0]*2, [0, 1]]` is read as a vector: its first item is a product, not a row.
        Expr::Node(Head::Vector, items) => return Ok(build::list(items)),
        other => other,
    };
    match &expr {
        Expr::Node(Head::Add, children) if has_matrix_operand(children) => {
            eval_add(&expr, children, settings)
        }
        Expr::Node(Head::Mul, children) if has_matrix_operand(children) => {
            eval_mul(&expr, children, settings)
        }
        Expr::Node(Head::Pow, children) if children.len() == 2 && is_matrix(&children[0]) => {
            eval_pow(&children[0], &children[1], settings)
        }
        Expr::Node(Head::Div, children)
            if children.len() == 2
                && matches!(children[1], Expr::Node(Head::Matrix, _))
                && !is_matrix(&children[0]) =>
        {
            eval_div(&expr, &children[0], &children[1], settings)
        }
        Expr::Node(Head::Div, children)
            if children.len() == 2 && is_matrix(&children[0]) && !is_matrix(&children[1]) =>
        {
            eval_scaled_down(&expr, &children[0], &children[1], settings)
        }
        Expr::Node(Head::Transpose, children) if children.len() == 1 && is_matrix(&children[0]) => {
            eval_transpose(&children[0], settings)
        }
        Expr::Node(Head::Fn(name), children) => eval_call(&expr, name, children, settings),
        _ => Ok(expr),
    }
}

/// Whether `expr` is a node [`eval`] can change: a vector, a call, or one with a vector or matrix
/// operand, negated or not.
fn may_evaluate(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Vector | Head::Fn(_), _) => true,
        Expr::Node(_, children) => has_matrix_operand(children),
        _ => false,
    }
}

// ---------------------------------------------------------------- Add

/// `Add` of matrix operands: same-shape matrices add entry by entry, a `Neg(M)` operand
/// subtracts. A sum mixing a matrix and a scalar is left unchanged.
fn eval_add(node: &Expr, children: &[Expr], settings: &EvalSettings) -> Result<Expr, EngineError> {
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
            Some(a) => a.add(&m).map_err(math)?,
        });
    }
    let m = acc.ok_or_else(|| EngineError::Internal("an Add without operands".to_owned()))?;
    from_matrix(&m, any_vector)
}

// ---------------------------------------------------------------- Neg

/// `Neg` of a vector or matrix: every entry negated, the shape kept.
fn eval_neg(child: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (ctx, m, is_vector) = matrix_arg(child, settings)?;
    from_matrix(&m.scale(&ctx.int(-1)), is_vector)
}

// ---------------------------------------------------------------- Mul

/// The running product of a `Mul`: a scalar, or a matrix with whether it came from a vector.
/// A vector-flagged matrix always has exactly one row: a vector is one row by default, and a
/// matrix * vector product is kept transposed to a row.
enum Acc {
    Scalar(Ex),
    Mat(Matrix, bool),
}

/// One operand of a `Mul`, after a `Neg` wrapper is stripped: a vector's items, a matrix
/// node, or a scalar expression.
enum Operand<'a> {
    Vector(&'a [Expr]),
    Matrix(&'a Expr),
    Scalar(&'a Expr),
}

/// `Mul` with a vector or matrix operand: the scalars are one scalar factor (a scale), the
/// matrix operands multiply left to right with `matmul`, in the typed order. A vector operand
/// is one row by default, a column when it stands to the right of a matrix (`M*v`), and
/// against another vector the dot product, a scalar (`v*w`). A matrix * vector product is
/// itself a vector (see [`Acc`]), so `M*v*w` is `(M*v)` dot `w`.
fn eval_mul(node: &Expr, children: &[Expr], settings: &EvalSettings) -> Result<Expr, EngineError> {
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
            Expr::Node(Head::Vector, items) => Operand::Vector(items),
            m if is_matrix(m) => Operand::Matrix(m),
            scalar => Operand::Scalar(scalar),
        };
        acc = Some(combine(acc, operand, &sign, &ctx)?);
    }
    match acc {
        None => Ok(node.clone()),
        Some(Acc::Scalar(s)) => from_ex(&s),
        Some(Acc::Mat(m, from_vector)) => from_matrix(&m, from_vector),
    }
}

/// Folds one classified `Mul` operand, scaled by `sign`, into the running product `acc`.
fn combine(
    acc: Option<Acc>,
    operand: Operand<'_>,
    sign: &Ex,
    ctx: &Context,
) -> Result<Acc, EngineError> {
    match operand {
        Operand::Vector(items) => {
            let row = row_matrix(ctx, items)?.scale(sign);
            Ok(match acc {
                None => Acc::Mat(row, true),
                Some(Acc::Scalar(s)) => Acc::Mat(row.scale(&s), true),
                Some(Acc::Mat(a, was_vector)) => {
                    let column = column_matrix(ctx, items)?.scale(sign);
                    let product = a.matmul(&column).map_err(math)?;
                    if was_vector {
                        // vector * vector: the dot product, a scalar.
                        Acc::Scalar(product.get(0, 0).clone())
                    } else {
                        // matrix * vector: the product transposed to a row.
                        Acc::Mat(product.transpose(), true)
                    }
                }
            })
        }
        Operand::Matrix(m) => {
            let (m, _) = to_matrix(ctx, m)?;
            let m = m.scale(sign);
            Ok(match acc {
                None => Acc::Mat(m, false),
                Some(Acc::Scalar(s)) => Acc::Mat(m.scale(&s), false),
                Some(Acc::Mat(a, was_vector)) => Acc::Mat(a.matmul(&m).map_err(math)?, was_vector),
            })
        }
        Operand::Scalar(scalar) => {
            let scalar = to_ex(ctx, scalar)?;
            Ok(match acc {
                None => Acc::Scalar(scalar),
                Some(Acc::Scalar(s)) => Acc::Scalar(&s * &scalar),
                Some(Acc::Mat(m, was_vector)) => Acc::Mat(m.scale(&scalar), was_vector),
            })
        }
    }
}

// ---------------------------------------------------------------- Pow

/// `Pow` of a vector or matrix base with the exponent `exp`: a positive integer exponent `n`
/// is `powi(n)`, `-1` the inverse, a negative integer `n` the inverse raised to `-n`. A
/// singular matrix has no inverse, so the node is left unchanged; a non-integer or zero
/// exponent stays as typed.
fn eval_pow(base: &Expr, exp: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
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
fn eval_div(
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
fn eval_scaled_down(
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

// ---------------------------------------------------------------- matrix functions

/// A `Fn` call of the matrix and vector functions, with its children already evaluated:
/// `det`, `row_reduce`, `rank`, `nullspace`, `adjugate`, `eigenvalues`, `eigenvectors`,
/// `charpoly` and `trace` take a vector or matrix argument (a symbol: `det(A)` stays). `minor`
/// and `cofactor` take a matrix and two 1-based indices; `dimension`, `element`,
/// `identity_matrix` and `cross` are evaluated when their arguments fit their form (see the
/// evaluators below). Every other call — another name, a wrong arity, a non-list argument such
/// as `trace(A)` — stays unchanged. (The transpose has its own head and is dispatched in
/// [`eval`].)
fn eval_call(
    node: &Expr,
    name: &Name,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    // A cell such as `element(A, r, 1)` with `r` still free stands for a number that only a
    // later substitution gives, so the function waits for it.
    let ready = |arg: &Expr| is_matrix(arg) && !entries_hold_list(arg);
    match (name.as_str(), children) {
        ("det", [arg]) if ready(arg) => eval_det(arg, settings),
        ("row_reduce", [arg]) if ready(arg) => eval_row_reduce(arg, settings),
        ("rank", [arg]) if ready(arg) => eval_rank(arg, settings),
        ("nullspace", [arg]) if ready(arg) => eval_nullspace(arg, settings),
        ("adjugate", [arg]) if ready(arg) => eval_adjugate(arg, settings),
        ("minor", [arg, row, col]) if ready(arg) => {
            eval_minor_or_cofactor(node, arg, row, col, settings, "minor", Matrix::minor)
        }
        ("cofactor", [arg, row, col]) if ready(arg) => {
            eval_minor_or_cofactor(node, arg, row, col, settings, "cofactor", Matrix::cofactor)
        }
        ("eigenvalues", [arg]) if ready(arg) => eval_eigenvalues(arg, settings),
        ("eigenvectors", [arg]) if ready(arg) => eval_eigenvectors(arg, settings),
        ("charpoly", [arg]) if ready(arg) => eval_charpoly(arg, &sym("w"), settings),
        ("charpoly", [arg, var]) if ready(arg) => eval_charpoly(arg, var, settings),
        ("trace", [arg]) if ready(arg) => eval_trace(arg, settings),
        ("dimension", [arg]) if is_matrix(arg) => eval_dimension(node, arg),
        ("element", [first, index @ ..]) => eval_element(node, first, index, settings),
        ("identity_matrix", [n]) => eval_identity_matrix(node, n, settings),
        ("cross", [u, v]) => eval_cross(node, u, v),
        _ => Ok(node.clone()),
    }
}

/// `det(M)`: the determinant of a square matrix, a scalar. A vector or a non-square matrix is
/// a math error.
fn eval_det(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "det")?;
    let det = m.det().map_err(math)?;
    from_ex(&det)
}

/// ``M` `` (a `Head::Transpose` of `M`): the transpose of a matrix. A vector transposes to
/// itself, so it comes back unchanged.
fn eval_transpose(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    if let Expr::Node(Head::Vector, items) = arg {
        refuse_nested_lists(items)?;
        return Ok(arg.clone());
    }
    let (_, m, _) = matrix_arg(arg, settings)?;
    from_matrix(&m.transpose(), false)
}

/// `row_reduce(M)`: the reduced row echelon form of the matrix, as a matrix.
fn eval_row_reduce(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (_, m, _) = matrix_arg(arg, settings)?;
    let (rref, _) = m.rref();
    from_matrix(&rref, false)
}

/// `rank(M)`: the number of independent rows of the matrix, a scalar. With parameters the
/// answer is the general one: special parameter values are not considered.
fn eval_rank(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (_, m, _) = matrix_arg(arg, settings)?;
    let rank = u64::try_from(m.rank())
        .map_err(|_| EngineError::Internal("a matrix rank that does not fit a u64".to_owned()))?;
    Ok(int(rank))
}

/// `nullspace(M)`: the basis vectors of the null space of the matrix, as the rows of the
/// result. With parameters the answer is the general one: special parameter values are not
/// considered. No basis vectors gives the empty list `[]`.
fn eval_nullspace(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (_, m, _) = matrix_arg(arg, settings)?;
    let vectors = m
        .nullspace()
        .iter()
        .map(|v| from_matrix(v, true))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(build::list(vectors))
}

/// `adjugate(M)`: the transpose of the cofactor matrix of a square matrix.
fn eval_adjugate(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "adjugate")?;
    let m = m.adjugate().map_err(math)?;
    from_matrix(&m, false)
}

/// `minor(M, i, j)` and `cofactor(M, i, j)`: the minor of a square matrix or its signed
/// cofactor, selected by `operation` and named `name` in the errors. Rows and columns are
/// 1-based; an index without an integer value in `1..=n` leaves the call unchanged, and a
/// matrix smaller than 2×2 is a math error.
fn eval_minor_or_cofactor(
    node: &Expr,
    arg: &Expr,
    row: &Expr,
    col: &Expr,
    settings: &EvalSettings,
    name: &str,
    operation: fn(&Matrix, usize, usize) -> Result<Ex, SymplexError>,
) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, name)?;
    let (n, _) = m.shape();
    if n < 2 {
        return Err(EngineError::Math(text!(
            "msg-engine-matrix-2x2",
            "{name}: requires at least a 2×2 matrix",
            name
        )));
    }
    let (Some(row), Some(col)) = (
        index_position(row, n, settings),
        index_position(col, n, settings),
    ) else {
        return Ok(node.clone());
    };
    from_ex(&operation(&m, row, col).map_err(math)?)
}

/// `eigenvalues(M)`: ONE result — a vector of equations `w = λ`, each eigenvalue as often as
/// its multiplicity, in symplex's order. A vector or a non-square matrix is a math error.
fn eval_eigenvalues(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "eigenvalues")?;
    let pairs = m.eigenvals_with_multiplicity().map_err(eigen_error)?;
    let mut items = Vec::new();
    for (value, multiplicity) in pairs {
        let root = eigen_relation(&value)?;
        items.extend(std::iter::repeat_n(root, multiplicity));
    }
    Ok(vector_node(items))
}

/// The equation `w = λ` naming the eigenvalue `value`.
fn eigen_relation(value: &Ex) -> Result<Expr, EngineError> {
    Ok(eq(sym("w"), from_ex(value)?))
}

/// `eigenvectors(M)`: ONE result — a vector of `[w = λ, v]` pairs, one pair per basis vector
/// of each eigenvalue, in the order of [`eval_eigenvalues`]: symplex's `eigenvects` reads the
/// same spectrum, so no reordering is needed. A defective eigenvalue has fewer pairs than its
/// multiplicity. A vector or a non-square matrix is a math error.
fn eval_eigenvectors(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "eigenvectors")?;
    let groups = m.eigenvects().map_err(eigen_error)?;
    let mut pairs = Vec::new();
    for (value, _, basis) in groups {
        let relation = eigen_relation(&value)?;
        for vector in &basis {
            pairs.push(vector_node(vec![
                relation.clone(),
                from_matrix(vector, true)?,
            ]));
        }
    }
    Ok(vector_node(pairs))
}

/// `charpoly(M, x)`: the determinant of `M - x*I`, expanded, with `x` the variable `w` of
/// [`eval_eigenvalues`] when the call names none. A vector or a non-square matrix is a math
/// error, as is a `var` that is no variable or that occurs in `M`, whose two meanings the
/// polynomial would merge.
fn eval_charpoly(arg: &Expr, var: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let name = match var {
        Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) => name,
        _ => {
            return Err(EngineError::Math(text!(
                "msg-engine-charpoly-variable",
                "charpoly: the second argument must be a variable"
            )));
        }
    };
    if free_variable_names(arg).contains(name) {
        let name = name.as_str();
        return Err(EngineError::Math(text!(
            "msg-engine-charpoly-occurs",
            "charpoly: {name} already occurs in the matrix; name another variable with charpoly(M, x)",
            name
        )));
    }
    let m = square_matrix(arg, settings, "charpoly")?;
    let x = m.get(0, 0).context().symbol(name.as_str());
    from_ex(&m.char_poly(&x).map_err(math)?)
}

/// The square matrix operand of `op`: a vector (a one-row matrix is not square as typed) or a
/// rectangular matrix is a math error naming `op`. The shape is refused here because symplex's
/// own error names an internal operation.
fn square_matrix(arg: &Expr, settings: &EvalSettings, op: &str) -> Result<Matrix, EngineError> {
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

// ---------------------------------------------------------------- trace, dimension, element

/// `trace(M)`: the sum of the diagonal of a square matrix, a scalar, symbolic cells included.
/// A vector or a non-square matrix is a math error (see [`square_matrix`]).
fn eval_trace(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "trace")?;
    from_ex(&m.trace().map_err(math)?)
}

/// `dimension(v)`: the number of elements of a vector, the number of rows of a matrix, a
/// scalar. Any other argument never reaches this function (see [`eval_call`]).
fn eval_dimension(node: &Expr, arg: &Expr) -> Result<Expr, EngineError> {
    // A vector's children are its elements, a matrix's its rows: the dimension is the child
    // count either way.
    let items = match arg {
        Expr::Node(Head::Vector | Head::Matrix, items) => items,
        _ => return Ok(node.clone()),
    };
    let count = u64::try_from(items.len())
        .map_err(|_| EngineError::Internal("a list length that does not fit a u64".to_owned()))?;
    Ok(int(count))
}

/// `element(v, k)`: the `k`-th element (1-based) of a vector; `element(M, j)`: the `j`-th row
/// of a matrix, a vector; `element(M, j, k)`: the cell at row `j`, column `k`. A non-list first
/// argument, a non-integer index and an out-of-range index stay as typed.
fn eval_element(
    node: &Expr,
    first: &Expr,
    index: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let found = match (first, index) {
        (Expr::Node(Head::Vector, items), [k]) => element_at(items, k, settings),
        (Expr::Node(Head::Matrix, rows), [j]) => element_at(rows, j, settings),
        (Expr::Node(Head::Matrix, rows), [j, k]) => {
            element_at(rows, j, settings).and_then(|row| match row {
                Expr::Node(Head::Vector, items) => element_at(&items, k, settings),
                _ => None,
            })
        }
        _ => None,
    };
    Ok(found.unwrap_or_else(|| node.clone()))
}

/// The 0-based position of a 1-based index into `n` slots, when the index reduces to an
/// integer in `1..=n`; `None` for anything else, so the call stays as typed.
fn index_position(expr: &Expr, n: usize, settings: &EvalSettings) -> Option<usize> {
    let index = usize::try_from(&integer_arg(expr, settings)?).ok()?;
    let index = index.checked_sub(1)?;
    (index < n).then_some(index)
}

/// The `at`-th entry (1-based) of `items`, when `at` reduces to an integer in `1..=items.len()`;
/// `None` for anything else, so the caller keeps the call as typed.
fn element_at(items: &[Expr], at: &Expr, settings: &EvalSettings) -> Option<Expr> {
    index_position(at, items.len(), settings)
        .and_then(|i| items.get(i))
        .cloned()
}

// ---------------------------------------------------------------- identity_matrix, cross

/// `identity_matrix(n)`: the `n` × `n` identity matrix, for an integer `n` from 1 up to
/// [`MAX_IDENTITY_SIZE`]. A non-integer `n`, an `n` ≤ 0 and an `n` above the cap stay as typed.
fn eval_identity_matrix(
    node: &Expr,
    n: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let Some(n) = identity_size(n, settings) else {
        return Ok(node.clone());
    };
    let rows = (0..n)
        .map(|i| (0..n).map(|j| int(u64::from(i == j))).collect())
        .collect();
    Ok(matrix_node(rows))
}

/// The side `n` of an `identity_matrix(n)` call that builds a matrix: an integer from 1 up to
/// [`MAX_IDENTITY_SIZE`] as a `usize`. `None` for anything else, so the call stays as typed.
fn identity_size(n: &Expr, settings: &EvalSettings) -> Option<usize> {
    // A negative `n` fails the `u64` conversion as well.
    let n = u64::try_from(&integer_arg(n, settings)?).ok()?;
    if n == 0 || n > MAX_IDENTITY_SIZE {
        return None;
    }
    usize::try_from(n).ok()
}

/// `cross(u, v)`: the cross product of two 3-vectors, a 3-vector, symbolic components
/// included. Two vectors of another length are a math error; a non-vector argument stays as
/// typed.
fn eval_cross(node: &Expr, u: &Expr, v: &Expr) -> Result<Expr, EngineError> {
    let (Expr::Node(Head::Vector, u), Expr::Node(Head::Vector, v)) = (u, v) else {
        return Ok(node.clone());
    };
    let ([a, b, c], [d, e, f]) = (u.as_slice(), v.as_slice()) else {
        let (first, second) = (u.len(), v.len());
        return Err(EngineError::Math(text!(
            "msg-engine-cross",
            "cross: requires two 3-vectors, got lengths {first} and {second}",
            first,
            second
        )));
    };
    // [a, b, c] × [d, e, f] = [b*f - c*e, c*d - a*f, a*e - b*d].
    let difference = |p: &Expr, q: &Expr, r: &Expr, s: &Expr| {
        add(vec![
            mul(vec![p.clone(), q.clone()]),
            neg(mul(vec![r.clone(), s.clone()])),
        ])
    };
    Ok(vector_node(vec![
        difference(b, f, c, e),
        difference(c, d, a, f),
        difference(a, e, b, d),
    ]))
}

// ---------------------------------------------------------------- helpers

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

/// Whether `expr` is a `Vector` or `Matrix` node.
pub(crate) fn is_matrix(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Vector | Head::Matrix, _))
}

/// Whether `expr` is or contains a vector or matrix node anywhere — a value no symplex tree
/// can hold, so no scalar conversion (`to_ex`) accepts it.
pub(crate) fn holds_list(expr: &Expr) -> bool {
    expr.any(is_matrix)
}

/// Whether any entry of the vector or matrix node `expr` contains a list below itself — an
/// entry that still waits for a substitution, so the node has no symplex matrix form yet. An
/// entry that is itself a list is a row or a nested list, which the node's own shape check
/// ([`refuse_nested_lists`]) refuses.
fn entries_hold_list(expr: &Expr) -> bool {
    let below = |entry: &Expr| match entry {
        Expr::Node(_, children) => children.iter().any(holds_list),
        _ => false,
    };
    match expr {
        Expr::Node(Head::Vector, items) => items.iter().any(below),
        Expr::Node(Head::Matrix, rows) => rows.iter().any(entries_hold_list),
        _ => false,
    }
}

/// Whether `expr` holds a list where a scalar is expected: an operand or entry that still
/// contains a vector or matrix node — an undecided list-valued `piecewise`, an `element` or
/// other matrix call with a free index —, which no symplex conversion can hold. Such a node
/// stays as typed until a substitution resolves the list and the final walk evaluates it. A
/// child that is itself a vector or matrix node is a matrix operand, not a scalar one — its
/// own entries are checked at its own node, bottom-up. The arms mirror [`eval`]'s dispatch:
/// each head `eval` rewrites has the arm that guards its operands.
fn holds_pending_list(expr: &Expr) -> bool {
    // The operand a child stands for: a `Neg` of a matrix is that matrix.
    fn operand(child: &Expr) -> &Expr {
        negated_matrix(child).unwrap_or(child)
    }
    // A matrix operand still waits when its entries hold a list, any other operand when it
    // holds one anywhere.
    let pending = |e: &Expr| {
        if is_matrix(e) {
            entries_hold_list(e)
        } else {
            holds_list(e)
        }
    };
    match expr {
        Expr::Node(Head::Vector | Head::Matrix, _) => entries_hold_list(expr),
        // A scalar among the matrices is never converted (see [`eval_add`]), so only a matrix
        // operand's entries can still wait here.
        Expr::Node(Head::Add, children) => children
            .iter()
            .any(|child| entries_hold_list(operand(child))),
        Expr::Node(Head::Mul, children) => children.iter().any(|child| pending(operand(child))),
        Expr::Node(Head::Neg | Head::Transpose, children) => children.iter().any(entries_hold_list),
        Expr::Node(Head::Pow, children) => {
            matches!(children.as_slice(), [base, _] if entries_hold_list(base))
        }
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [a, b] => pending(a) || pending(b),
            _ => false,
        },
        // A call's arguments are guarded where they are converted: the matrix functions by
        // the `ready` test in [`eval_call`], the others work on the syntax tree directly.
        _ => false,
    }
}

/// Whether any child is a vector or matrix operand, a `Neg` of one included.
fn has_matrix_operand(children: &[Expr]) -> bool {
    children
        .iter()
        .any(|child| is_matrix(child) || negated_matrix(child).is_some())
}

/// The vector or matrix operand of a `Neg` node, if `expr` is one.
fn negated_matrix(expr: &Expr) -> Option<&Expr> {
    if let Expr::Node(Head::Neg, children) = expr
        && let [inner] = children.as_slice()
        && is_matrix(inner)
    {
        Some(inner)
    } else {
        None
    }
}

/// A `Vector` or `Matrix` node as a symplex matrix in `ctx`, with whether it was a vector.
fn to_matrix(ctx: &Context, expr: &Expr) -> Result<(Matrix, bool), EngineError> {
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
fn row_matrix(ctx: &Context, items: &[Expr]) -> Result<Matrix, EngineError> {
    Matrix::new(vec![entry_exprs(ctx, items)?]).map_err(math)
}

/// A vector's entries as one column of a symplex matrix.
fn column_matrix(ctx: &Context, items: &[Expr]) -> Result<Matrix, EngineError> {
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
fn refuse_nested_lists(items: &[Expr]) -> Result<(), EngineError> {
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
fn from_matrix(m: &Matrix, from_vector: bool) -> Result<Expr, EngineError> {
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

/// The integer value of a matrix exponent: an `Int`, an integer `Rational`, or a `Neg` of one.
fn integer_value(expr: &Expr) -> Option<BigInt> {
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
fn integer_arg(expr: &Expr, settings: &EvalSettings) -> Option<BigInt> {
    if !all_names(expr).is_empty() {
        return None;
    }
    let value = reduce_number(expr, settings)?;
    value.is_integer().then(|| value.numer().clone())
}
