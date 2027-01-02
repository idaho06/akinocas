//! The matrix pass of Simplify's walk (`Matrix` and `Vector` nodes).
//!
//! Only a node with a vector or matrix operand is rewritten: `Add` (same-shape matrices sum,
//! a `Neg(M)` operand subtracts), `Neg` (every entry negated), `Mul` (scalars are a scalar
//! factor, the matrix operands multiply left to right in the typed order), `Div` (a scalar over
//! a matrix is the scalar times the inverse, so `1/M` is `M^(-1)`), `Pow` (a positive
//! integer exponent is `powi`, `0` the identity of the size, `-1` the inverse, a negative
//! integer the inverse to a power, a name declared a positive integer the symbolic power,
//! `1/2` the square root and the base `e` the exponential of a square matrix — see
//! [`analysis`]) and the matrix and vector function calls (see [`eval_call`]), plus the
//! transpose ``M` `` (`Head::Transpose`, the postfix backquote).
//! Everything else is returned unchanged. A vector is one row by default, but as the right
//! operand of a matrix product it is a column, and `vector * vector` is the dot product, a
//! scalar.
//!
//! A list-valued `piecewise` whose conditions decide is resolved to its selected value before
//! anything else, since its values are lists no symplex tree holds (see
//! [`super::piecewise::resolve_piecewise`]). A node that still holds a list where a scalar is
//! expected stays as typed (see [`holds_pending_list`]).

pub(crate) mod analysis;
mod arithmetic;
mod calls;
mod convert;
pub(crate) mod readable;

pub(crate) use self::analysis::MatrixFunction;
pub(crate) use self::calls::eigen_error;
pub(crate) use self::convert::{
    integer_value, known_singular, matrix_arg, shape_name, shape_name_of,
};
pub(crate) use self::readable::TooLong;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{self, sym};
use acas_expr::{Expr, Head, Name};
use acas_i18n::Text;
use num_bigint::BigInt;
use symplex::matrix::Matrix;

use self::arithmetic::{eval_add, eval_div, eval_mul, eval_neg, eval_pow, eval_scaled_down};
use self::calls::{
    eval_adjugate, eval_charpoly, eval_cross, eval_det, eval_dimension, eval_eigenvalues,
    eval_eigenvectors, eval_element, eval_elementwise, eval_identity_matrix,
    eval_minor_or_cofactor, eval_nullspace, eval_rank, eval_row_reduce, eval_trace, eval_transpose,
};
use crate::ops::contains_empty_list;

/// Evaluates the vector and matrix arithmetic of `expr` in a fresh symplex context (the
/// children are already evaluated: Simplify's walk is bottom-up). A list-valued `piecewise`
/// whose conditions decide is first resolved to its selected value (see
/// [`super::piecewise::resolve_piecewise`]); a node holding a `piecewise` condition with an
/// undefined side stays as typed, since converting its entries would hand symplex a condition
/// between NaN sides, which it decides (see [`super::piecewise::holds_undefined`]). A node
/// without a vector or matrix operand — a matrix function of a symbol such as `det(A)`
/// included —, a sum mixing a matrix and a scalar, a matrix power whose exponent is neither
/// an integer literal nor a name declared a positive integer, a quotient whose numerator is not
/// a scalar or whose denominator is not a matrix (a vector or matrix over a scalar excepted,
/// see [`arithmetic::eval_scaled_down`]), a singular matrix inverse, and a node still holding a
/// list where a scalar is expected (see [`holds_pending_list`]) stay unchanged; a shape
/// mismatch is a math error. A node holding the empty list `[]` anywhere also stays
/// unchanged: no symplex matrix has zero entries (see [`contains_empty_list`]). The vector and
/// matrix calls that fit their form are evaluated by [`eval_call`], the matrix functions of a
/// square matrix by [`analysis`], whose warnings go to `warnings` and whose results too long to
/// read keep the call as typed unless `too_long` stands them (see [`TooLong`]). A list whose
/// entries have become rows of one length is the matrix they spell (see [`build::list`]).
pub(crate) fn eval(
    expr: Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Result<Expr, EngineError> {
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
            eval_pow(&expr, children, settings, warnings, too_long)
        }
        // `e^M` is the matrix exponential of `M` (see [`analysis`]); any other scalar base
        // with a matrix exponent stays as typed.
        Expr::Node(Head::Pow, children)
            if children.len() == 2
                && matches!(&children[0], Expr::Sym(name) if name.as_str() == "e")
                && is_matrix(&children[1]) =>
        {
            eval_pow(&expr, children, settings, warnings, too_long)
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
        Expr::Node(Head::Fn(name), children) => {
            eval_call(&expr, name, children, settings, warnings, too_long)
        }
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

// ---------------------------------------------------------------- matrix functions

/// A `Fn` call of the matrix and vector functions, with its children already evaluated:
/// `det`, `row_reduce`, `rank`, `nullspace`, `adjugate`, `eigenvalues`, `eigenvectors`,
/// `charpoly` and `trace` take a vector or matrix argument (a symbol: `det(A)` stays). `minor`
/// and `cofactor` take a matrix and two 1-based indices; `dimension`, `element`,
/// `identity_matrix` and `cross` are evaluated when their arguments fit their form (see the
/// evaluators below). `conj`, `re`, `im`, `floor` and `ceil` of a vector or matrix, and `mod`
/// with one as first argument, apply to each element, simplified (see
/// [`calls::eval_elementwise`]); a nested list and a `mod` divisor that holds a list keep the
/// call as typed. A matrix function of a square matrix — `exp`, `ln`, `sqrt` — is evaluated
/// by [`analysis`], which keeps the call as typed for a result too long to read unless
/// `too_long` stands it (see [`TooLong`]). Every other call — another name, a wrong arity, a
/// non-list argument such as `trace(A)` — stays unchanged. (The transpose has its own head and
/// is dispatched in [`eval`].)
fn eval_call(
    node: &Expr,
    name: &Name,
    children: &[Expr],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
    too_long: TooLong,
) -> Result<Expr, EngineError> {
    // A matrix function of a square matrix answers before the call-shape rules below.
    if let Some((function, arg)) = analysis_call(node) {
        return analysis::eval(function, node, arg, settings, warnings, too_long);
    }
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
        (_, [arg, rest @ ..]) if applies_elementwise(name.as_str(), children) => {
            eval_elementwise(name, arg, rest, settings, warnings)
        }
        _ => Ok(node.clone()),
    }
}

// ---------------------------------------------------------------- helpers

/// Whether `expr` is a `Vector` or `Matrix` node.
pub(crate) fn is_matrix(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Vector | Head::Matrix, _))
}

/// Whether `expr` is a square matrix node: a matrix — not a vector — with as many rows as
/// columns. Only a square matrix has the matrix functions (see [`analysis`]).
pub(crate) fn square_matrix_node(expr: &Expr) -> bool {
    matches!(shape_dims(expr), Some((false, nrows, ncols)) if nrows == ncols)
}

/// The matrix function call `expr` makes of a square matrix whose entries hold no pending
/// list, if any: the function and its matrix argument — `exp(M)`, `ln(M)`, `sqrt(M)`, `e^M`
/// and `M^(1/2)` (see [`analysis`]). Any other node — a vector or non-square argument, an
/// entry still waiting for a substitution — has no matrix function form and stays as typed.
pub(crate) fn analysis_call(expr: &Expr) -> Option<(MatrixFunction, &Expr)> {
    let Expr::Node(head, children) = expr else {
        return None;
    };
    let square_ready = |arg: &Expr| square_matrix_node(arg) && !entries_hold_list(arg);
    match head {
        Head::Fn(name) => {
            let [arg] = children.as_slice() else {
                return None;
            };
            let function = match name.as_str() {
                "exp" => MatrixFunction::Exp,
                "ln" => MatrixFunction::Ln,
                "sqrt" => MatrixFunction::Sqrt,
                _ => return None,
            };
            square_ready(arg).then_some((function, arg))
        }
        Head::Pow => {
            let [base, exp] = children.as_slice() else {
                return None;
            };
            if matches!(base, Expr::Sym(name) if name.as_str() == "e") && square_ready(exp) {
                return Some((MatrixFunction::Exp, exp));
            }
            (is_half_exponent(exp) && square_ready(base)).then_some((MatrixFunction::Sqrt, base))
        }
        _ => None,
    }
}

/// Whether `name(args)` applies to each element of a vector or matrix: `conj`, `re`, `im`,
/// `floor` and `ceil` of one, and `mod` with one as first argument and a divisor that is no list.
/// A nested list has no element to apply to, so such a call keeps its form.
pub(crate) fn applies_elementwise(name: &str, args: &[Expr]) -> bool {
    let flat = |items: &[Expr]| !items.iter().any(holds_list);
    let arg = match (name, args) {
        ("conj" | "re" | "im" | "floor" | "ceil", [arg]) => arg,
        ("mod", [arg, divisor]) if !holds_list(divisor) => arg,
        _ => return false,
    };
    match arg {
        Expr::Node(Head::Vector, items) => flat(items),
        Expr::Node(Head::Matrix, rows) => rows
            .iter()
            .all(|row| matches!(row, Expr::Node(Head::Vector, cells) if flat(cells))),
        _ => false,
    }
}

/// Whether `expr` holds a call that only the matrix pass values: a matrix function of a square
/// matrix or a function of a number taken element by element. Approximate simplifies such an
/// expression first.
pub(crate) fn holds_matrix_pass_call(expr: &Expr) -> bool {
    expr.any(|node| {
        analysis_call(node).is_some()
            || matches!(node, Expr::Node(Head::Fn(name), args)
                if applies_elementwise(name.as_str(), args))
    })
}

/// Whether `exp` is the literal exponent one half: the rational `1/2` or the quotient `1/2`
/// as typed — the matrix pass runs before any simplification folds the quotient into a
/// rational.
pub(crate) fn is_half_exponent(exp: &Expr) -> bool {
    crate::present::is_half(exp)
        || matches!(exp, Expr::Node(Head::Div, sides) if matches!(sides.as_slice(), [Expr::Int(n), Expr::Int(d)] if n == &BigInt::from(1) && d == &BigInt::from(2)))
}

/// Whether `expr` is or contains a vector or matrix node anywhere — a value no symplex tree
/// can hold, so no scalar conversion (`to_ex`) accepts it.
pub(crate) fn holds_list(expr: &Expr) -> bool {
    expr.any(is_matrix)
}

/// The shape of a vector or matrix node: whether it is a vector, and its row and column
/// counts — a vector is one row. `None` for a scalar or a matrix whose first row is not a
/// node, which no conversion accepts either.
pub(crate) fn shape_dims(expr: &Expr) -> Option<(bool, usize, usize)> {
    match expr {
        Expr::Node(Head::Vector, items) => Some((true, 1, items.len())),
        Expr::Node(Head::Matrix, rows) => match rows.first() {
            Some(Expr::Node(_, cells)) => Some((false, rows.len(), cells.len())),
            _ => None,
        },
        _ => None,
    }
}

/// Whether any entry of the vector or matrix node `expr` contains a list below itself — an
/// entry that still waits for a substitution, so the node has no symplex matrix form yet. An
/// entry that is itself a list is a row or a nested list, which the node's own shape check
/// ([`convert::refuse_nested_lists`]) refuses.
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
        // A scalar among the matrices is never converted (see [`arithmetic::eval_add`]), so
        // only a matrix operand's entries can still wait here.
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
pub(crate) fn negated_matrix(expr: &Expr) -> Option<&Expr> {
    if let Expr::Node(Head::Neg, children) = expr
        && let [inner] = children.as_slice()
        && is_matrix(inner)
    {
        Some(inner)
    } else {
        None
    }
}
