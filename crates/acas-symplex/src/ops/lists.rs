//! Evaluation of the list generators `vector` and `iterates`.
//!
//! The operations that work on an expression (Simplify, Expand, Factor, Approximate) run
//! [`evaluate`] on the request's expression first (see [`crate::engine`]), so a generator is a
//! literal list by the time the operation maps over the expression. Invariants: the walk is
//! bottom-up, so a generator inside another generator's body or bounds is evaluated first; a
//! generator whose bounds or count do not reduce to exact numbers is left unchanged; and a
//! range's element count is computed exactly before anything is built, so a range of more than
//! [`MAX_ELEMENTS`] elements is refused without looping.

use acas_engine::{EngineError, EvalSettings, SimplifyOptions};
use acas_expr::names::is_list_generator;
use acas_expr::{Expr, Head, build, substitute};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

/// The most elements a generator may build: `vector` counts its range, `iterates` its steps.
const MAX_ELEMENTS: u64 = 1000;

/// Replaces every evaluable `vector`/`iterates` node of `expr` by the list it builds, walking
/// bottom-up (children first); every other node keeps its shape with its children evaluated.
pub(crate) fn evaluate(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let Expr::Node(head, children) = expr else {
        return Ok(expr.clone());
    };
    let children = children
        .iter()
        .map(|child| evaluate(child, settings))
        .collect::<Result<Vec<_>, EngineError>>()?;
    let node = Expr::Node(head.clone(), children);
    if let Expr::Node(Head::Fn(name), _) = &node
        && is_list_generator(name.as_str())
    {
        return eval_generator(&node, settings);
    }
    Ok(node)
}

/// Evaluates one list-generator node (its children are already evaluated). A node whose
/// arguments do not fit its generator's form is returned unchanged.
fn eval_generator(node: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let Expr::Node(Head::Fn(name), children) = node else {
        return Ok(node.clone());
    };
    match name.as_str() {
        "vector" => eval_vector(node, children, settings),
        "iterates" => eval_iterates(node, children, settings),
        _ => Ok(node.clone()),
    }
}

// ---------------------------------------------------------------- vector

/// `vector(e, k, a, b, step)`, `vector(e, k, a, b)` (step 1) and `vector(e, k, n)` (`a = 1`,
/// `b = n`, and `n` an integer): the list of `e` with `k` at `a, a + step, …` while not past
/// `b`. A bound or step that does not reduce to an exact number leaves the call unchanged.
fn eval_vector(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [body, var, rest @ ..] = children else {
        return Ok(node.clone());
    };
    let Expr::Sym(var) = var else {
        return Ok(node.clone());
    };
    let one = || BigRational::from_integer(BigInt::from(1));
    let (a, b, step) = match rest {
        [n] => {
            let Some(n) = reduce_number(n, settings) else {
                return Ok(node.clone());
            };
            // The one-bound form counts from 1, so `n` must be an integer.
            if !n.is_integer() {
                return Ok(node.clone());
            }
            (one(), n, one())
        }
        [a, b] => {
            let (Some(a), Some(b)) = (reduce_number(a, settings), reduce_number(b, settings))
            else {
                return Ok(node.clone());
            };
            (a, b, one())
        }
        [a, b, step] => {
            let (Some(a), Some(b), Some(step)) = (
                reduce_number(a, settings),
                reduce_number(b, settings),
                reduce_number(step, settings),
            ) else {
                return Ok(node.clone());
            };
            (a, b, step)
        }
        _ => return Ok(node.clone()),
    };
    if step.numer().sign() == Sign::NoSign {
        return Err(EngineError::Unsupported(
            "vector: the step is zero, so the range never ends".to_owned(),
        ));
    }
    let count = range_len(&a, &b, &step);
    if count.sign() != Sign::Plus {
        // A `Vector` needs at least one child, so an empty range is an error, not a list.
        return Err(EngineError::Unsupported(
            "vector: the range is empty".to_owned(),
        ));
    }
    if count > BigInt::from(MAX_ELEMENTS) {
        return Err(EngineError::Unsupported(format!(
            "vector: more than {MAX_ELEMENTS} elements"
        )));
    }
    let count = usize::try_from(&count).map_err(|_| {
        EngineError::Internal("an element count of at most 1000 does not fit a usize".to_owned())
    })?;
    let mut elements = Vec::with_capacity(count);
    for j in 0..count {
        let value = &a + BigRational::from_integer(BigInt::from(j)) * &step;
        let substituted = substitute(body, &[(Expr::Sym(var.clone()), literal(&value))]);
        // The element is simplified like Derive's VECTOR, which evaluates the body at each
        // value (`x^1` folds to `x`), so the operation mapping over the list sees plain entries.
        elements.push(simplify_one(&substituted, settings)?);
    }
    Ok(list_node(elements))
}

/// The number of elements of the range `a, a + step, …` while not past `b`, as an exact
/// integer: `floor((b - a)/step) + 1`, which is ≤ 0 when the range is empty. A negative step
/// counts down, so the same formula holds for it.
fn range_len(a: &BigRational, b: &BigRational, step: &BigRational) -> BigInt {
    ((b - a) / step).floor().to_integer() + BigInt::from(1)
}

// ---------------------------------------------------------------- iterates

/// `iterates(f, x, x0, n)`: the list of the `n + 1` terms starting at `x0`, each next one the
/// simplification of `f` with `x` at the previous term, so the terms stay small. `n` must reduce
/// to a non-negative integer, else the call is left unchanged.
fn eval_iterates(
    node: &Expr,
    children: &[Expr],
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    let [body, var, start, count] = children else {
        return Ok(node.clone());
    };
    let Expr::Sym(var) = var else {
        return Ok(node.clone());
    };
    let Some(n) = reduce_number(count, settings) else {
        return Ok(node.clone());
    };
    if !n.is_integer() || n.numer().sign() == Sign::Minus {
        return Ok(node.clone());
    }
    if n.numer() > &BigInt::from(MAX_ELEMENTS) {
        return Err(EngineError::Unsupported(format!(
            "iterates: more than {MAX_ELEMENTS} steps"
        )));
    }
    let steps = usize::try_from(n.to_integer()).map_err(|_| {
        EngineError::Internal("a step count of at most 1000 does not fit a usize".to_owned())
    })?;
    let mut term = simplify_one(start, settings)?;
    let mut elements = Vec::with_capacity(steps + 1);
    elements.push(term.clone());
    for _ in 0..steps {
        let next = substitute(body, &[(Expr::Sym(var.clone()), term)]);
        term = simplify_one(&next, settings)?;
        elements.push(term.clone());
    }
    Ok(list_node(elements))
}

/// `expr` simplified with the default options; Simplify gives exactly one result.
fn simplify_one(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let output = super::simplify::run(expr, &SimplifyOptions::default(), settings)?;
    let mut results = output.results.into_iter();
    match (results.next(), results.next()) {
        (Some(only), None) => Ok(only),
        _ => Err(EngineError::Internal(
            "simplify did not give exactly one result".to_owned(),
        )),
    }
}

// ---------------------------------------------------------------- helpers

/// The exact value of `expr` reduced to a literal number: `expr` simplified with the default
/// options, then read as a literal (see [`literal_value`]). `None` when it does not reduce to a
/// number — a symbol, a non-numeric expression, a failed simplification — in which case the
/// generator is left unchanged.
fn reduce_number(expr: &Expr, settings: &EvalSettings) -> Option<BigRational> {
    let output = super::simplify::run(expr, &SimplifyOptions::default(), settings).ok()?;
    let [result] = output.results.as_slice() else {
        return None;
    };
    literal_value(result)
}

/// The exact value of a literal number: an `Int`, `Rational` or `Decimal`, or a `Neg` or `Div` of
/// those (`-2`, `1/2`). `None` for anything else.
fn literal_value(expr: &Expr) -> Option<BigRational> {
    match expr {
        Expr::Int(n) => Some(BigRational::from_integer(n.clone())),
        Expr::Rational(q) => Some(q.clone()),
        Expr::Decimal(d) => d.value(),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [inner] => literal_value(inner).map(|v| -v),
            _ => None,
        },
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [a, b] => {
                let (x, y) = (literal_value(a)?, literal_value(b)?);
                if y.numer().sign() == Sign::NoSign {
                    None
                } else {
                    Some(x / y)
                }
            }
            _ => None,
        },
        _ => None,
    }
}

/// The exact value `q` as a literal expression: an `Int` when integral, else a `Rational`,
/// wrapped in `Neg` when negative (literals are ≥ 0 in normal form).
fn literal(q: &BigRational) -> Expr {
    let negative = q.numer().sign() == Sign::Minus;
    let magnitude = if negative { -q } else { q.clone() };
    let positive = if magnitude.is_integer() {
        Expr::Int(magnitude.to_integer())
    } else {
        Expr::Rational(magnitude)
    };
    if negative {
        build::neg(positive)
    } else {
        positive
    }
}

/// The list of `elements` as a node: a `Matrix` when every element is itself a `Vector` of the
/// same length (≥ 1), else a `Vector`.
fn list_node(elements: Vec<Expr>) -> Expr {
    let mut row_len = None;
    for element in &elements {
        let Expr::Node(Head::Vector, items) = element else {
            return build::vector(elements);
        };
        match row_len {
            None => row_len = Some(items.len()),
            Some(len) if len != items.len() => return build::vector(elements),
            _ => {}
        }
    }
    match row_len {
        Some(len) if len >= 1 => build::node(Head::Matrix, elements),
        _ => build::vector(elements),
    }
}
