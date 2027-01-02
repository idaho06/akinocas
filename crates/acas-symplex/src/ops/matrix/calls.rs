//! Matrix and vector function evaluators keep call-shape checks next to their symplex operations.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{
    self, add, eq, int, matrix as matrix_node, mul, neg, sym, vector as vector_node,
};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Head, Name, free_variable_names};
use acas_i18n::Text;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::matrix::Matrix;

use super::convert::{
    from_matrix, index_position, integer_arg, matrix_arg, refuse_nested_lists, square_matrix,
};
use crate::context::{from_ex, math};
use crate::ops::lists::simplify_one;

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

/// `det(M)`: the determinant of a square matrix, a scalar. A vector or a non-square matrix is
/// a math error.
pub(super) fn eval_det(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "det")?;
    let det = m.det().map_err(math)?;
    from_ex(&det)
}

/// ``M` `` (a `Head::Transpose` of `M`): the transpose of a matrix. A vector transposes to
/// itself, so it comes back unchanged.
pub(super) fn eval_transpose(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    if let Expr::Node(Head::Vector, items) = arg {
        refuse_nested_lists(items)?;
        return Ok(arg.clone());
    }
    let (_, m, _) = matrix_arg(arg, settings)?;
    from_matrix(&m.transpose(), false)
}

/// `row_reduce(M)`: the reduced row echelon form of the matrix, as a matrix.
pub(super) fn eval_row_reduce(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (_, m, _) = matrix_arg(arg, settings)?;
    let (rref, _) = m.rref();
    from_matrix(&rref, false)
}

/// `rank(M)`: the number of independent rows of the matrix, a scalar. With parameters the
/// answer is the general one: special parameter values are not considered.
pub(super) fn eval_rank(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (_, m, _) = matrix_arg(arg, settings)?;
    let rank = u64::try_from(m.rank())
        .map_err(|_| EngineError::Internal("a matrix rank that does not fit a u64".to_owned()))?;
    Ok(int(rank))
}

/// `nullspace(M)`: the basis vectors of the null space of the matrix, as the rows of the
/// result. With parameters the answer is the general one: special parameter values are not
/// considered. No basis vectors gives the empty list `[]`.
pub(super) fn eval_nullspace(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (_, m, _) = matrix_arg(arg, settings)?;
    let vectors = m
        .nullspace()
        .iter()
        .map(|v| from_matrix(v, true))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(build::list(vectors))
}

/// `adjugate(M)`: the transpose of the cofactor matrix of a square matrix.
pub(super) fn eval_adjugate(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "adjugate")?;
    let m = m.adjugate().map_err(math)?;
    from_matrix(&m, false)
}

/// `minor(M, i, j)` and `cofactor(M, i, j)`: the minor of a square matrix or its signed
/// cofactor, selected by `operation` and named `name` in the errors. Rows and columns are
/// 1-based; an index without an integer value in `1..=n` leaves the call unchanged, and a
/// matrix smaller than 2×2 is a math error.
pub(super) fn eval_minor_or_cofactor(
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
pub(super) fn eval_eigenvalues(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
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
pub(super) fn eval_eigenvectors(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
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
pub(super) fn eval_charpoly(
    arg: &Expr,
    var: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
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

// ---------------------------------------------------------------- trace, dimension, element

/// `trace(M)`: the sum of the diagonal of a square matrix, a scalar, symbolic cells included.
/// A vector or a non-square matrix is a math error (see [`super::convert::square_matrix`]).
pub(super) fn eval_trace(arg: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let m = square_matrix(arg, settings, "trace")?;
    from_ex(&m.trace().map_err(math)?)
}

/// `dimension(v)`: the number of elements of a vector, the number of rows of a matrix, a
/// scalar. Any other argument never reaches this function (see [`super::eval_call`]).
pub(super) fn eval_dimension(node: &Expr, arg: &Expr) -> Result<Expr, EngineError> {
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
pub(super) fn eval_element(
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
pub(super) fn eval_identity_matrix(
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
pub(super) fn eval_cross(node: &Expr, u: &Expr, v: &Expr) -> Result<Expr, EngineError> {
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

// ---------------------------------------------------------------- element by element

/// `name` applied to each element of the vector or matrix `arg`, with `rest` as the trailing
/// arguments (the divisor of a `mod` call), for a call that
/// [`applies_elementwise`](super::applies_elementwise): every element becomes the call
/// `name(element, …rest)` and the whole is simplified (see [`simplify_one`]), so each element
/// comes back as its value in the argument's own head and shape.
pub(super) fn eval_elementwise(
    name: &Name,
    arg: &Expr,
    rest: &[Expr],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<Expr, EngineError> {
    let call = |element: &Expr| {
        Expr::Node(
            Head::Fn(name.clone()),
            std::iter::once(element.clone())
                .chain(rest.iter().cloned())
                .collect(),
        )
    };
    let each = |items: &[Expr]| Expr::Node(Head::Vector, items.iter().map(call).collect());
    let mapped = match arg {
        Expr::Node(Head::Matrix, rows) => Expr::Node(
            Head::Matrix,
            rows.iter()
                .map(|row| match row {
                    Expr::Node(_, cells) => each(cells),
                    other => other.clone(),
                })
                .collect(),
        ),
        Expr::Node(_, items) => each(items),
        other => other.clone(),
    };
    simplify_one(&mapped, settings, warnings)
}
