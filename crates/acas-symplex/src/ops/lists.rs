//! Evaluation of the list generators `vector` and `iterates`.
//!
//! The operations that work on an expression (Simplify, Expand, Factor, Approximate) run
//! [`evaluate`] on the request's expression first (see [`crate::engine`]), so a generator is a
//! literal list by the time the operation maps over the expression. Invariants: the walk is
//! bottom-up, so a generator inside another generator's body or bounds is evaluated first; a
//! binder inside a generator's body that binds the generator's variable is evaluated before the
//! generator's value is substituted for that variable (the substitution keeps the variable
//! bound inside the binder); a generator whose bounds or count do not reduce to exact numbers
//! is left unchanged; and a range's element count is computed exactly before anything is
//! built, so a range of more than [`MAX_ELEMENTS`] elements is refused without looping.

use acas_engine::{EngineError, EvalSettings, SimplifyOptions};
use acas_expr::names::is_list_generator;
use acas_expr::{Expr, Head, Name, build, substitute};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::simplify::{numeric_value, rational_literal};

/// The most elements a generator may build: `vector` counts its range, `iterates` its steps.
const MAX_ELEMENTS: u64 = 1000;

/// Replaces every evaluable `vector`/`iterates` node of `expr` by the list it builds, walking
/// bottom-up (children first); every other node keeps its shape with its children evaluated. An
/// expression with no generator is returned as it is, without rebuilding it.
pub(crate) fn evaluate(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    if contains_generator(expr) {
        walk(expr, settings)
    } else {
        Ok(expr.clone())
    }
}

/// Whether `expr` has a `vector` or `iterates` node anywhere.
fn contains_generator(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) if is_list_generator(name.as_str()) => true,
        Expr::Node(_, children) => children.iter().any(contains_generator),
        _ => false,
    }
}

fn walk(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let Expr::Node(head, children) = expr else {
        return Ok(expr.clone());
    };
    let children = children
        .iter()
        .map(|child| walk(child, settings))
        .collect::<Result<Vec<_>, EngineError>>()?;
    let node = Expr::Node(head.clone(), children);
    // A node whose arguments do not fit its generator's form is returned unchanged.
    match &node {
        Expr::Node(Head::Fn(name), children) if name.as_str() == "vector" => {
            eval_vector(&node, children, settings)
        }
        Expr::Node(Head::Fn(name), children) if name.as_str() == "iterates" => {
            eval_iterates(&node, children, settings)
        }
        _ => Ok(node),
    }
}

// ---------------------------------------------------------------- vector

/// `vector(e, k, a, b, step)`, `vector(e, k, a, b)` (step 1) and `vector(e, k, n)` (`a = 1`,
/// `b = n`, and `n` an integer): the list of `e` with `k` at `a, a + step, …` while not past
/// `b`. A bound or step that does not reduce to an exact number leaves the call unchanged.
/// A binder inside `e` that binds `k` is evaluated once, before the loop (see
/// [`evaluate_inner_binders`]), so each element is `e` at the value rather than a function
/// of `k`.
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
    let Some((a, b, step)) = reduce_bounds(rest, settings) else {
        return Ok(node.clone());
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
    let body = evaluate_inner_binders(body, var, settings);
    let mut elements = Vec::with_capacity(count);
    let mut value = a.clone();
    for _ in 0..count {
        let substituted = substitute(&body, &[(Expr::Sym(var.clone()), rational_literal(&value))]);
        // The element is simplified like Derive's VECTOR, which evaluates the body at each
        // value (`x^1` folds to `x`), so the operation mapping over the list sees plain entries.
        elements.push(simplify_one(&substituted, settings)?);
        value += &step;
    }
    Ok(list_node(elements))
}

/// The `(a, b, step)` of a `vector` call's trailing arguments: `n` — the range counts from 1
/// with step 1, so `n` must be an integer — `a, b` (step 1), or `a, b, step`. `None` when an
/// argument does not reduce to an exact number or the count is not an integer, in which case
/// the call is left unchanged.
fn reduce_bounds(
    rest: &[Expr],
    settings: &EvalSettings,
) -> Option<(BigRational, BigRational, BigRational)> {
    let numbers = rest
        .iter()
        .map(|arg| reduce_number(arg, settings))
        .collect::<Option<Vec<_>>>()?;
    match numbers.as_slice() {
        [n] if n.is_integer() => Some((one(), n.clone(), one())),
        [a, b] => Some((a.clone(), b.clone(), one())),
        [a, b, step] => Some((a.clone(), b.clone(), step.clone())),
        _ => None,
    }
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
/// to a non-negative integer, else the call is left unchanged. A binder inside `f` that binds
/// `x` is evaluated once, before the loop (see [`evaluate_inner_binders`]), so each term is a
/// number rather than a function of `x`.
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
    let body = evaluate_inner_binders(body, var, settings);
    let mut elements = Vec::with_capacity(steps + 1);
    elements.push(term.clone());
    for _ in 0..steps {
        let next = substitute(&body, &[(Expr::Sym(var.clone()), term)]);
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

/// `body` with every binder on `var` evaluated, walking bottom-up (children first): a node
/// whose head [`Head::is_binder`] and whose bound variable is `var` is replaced by its
/// simplification (see [`simplify_one`]). The generators call this on their body before
/// substituting their value for `var`, because [`substitute`] keeps `var` bound inside such a
/// node and never reaches its body. A binder whose simplification fails is kept unchanged, a
/// simplification that is still a binder is kept as it is, and a binder on another variable is
/// left alone.
fn evaluate_inner_binders(body: &Expr, var: &Name, settings: &EvalSettings) -> Expr {
    let Expr::Node(head, children) = body else {
        return body.clone();
    };
    let children = children
        .iter()
        .map(|child| evaluate_inner_binders(child, var, settings))
        .collect::<Vec<_>>();
    let node = Expr::Node(head.clone(), children);
    if head.is_binder() && node.bound_variable() == Some(var) {
        simplify_one(&node, settings).unwrap_or(node)
    } else {
        node
    }
}

/// The exact value of `expr` reduced to a literal number: `expr` simplified with the default
/// options (see [`simplify_one`]), then read as a literal (see
/// [`super::simplify::numeric_value`]). `None` when it does not reduce to a number — a symbol,
/// a non-numeric expression, a failed simplification — in which case the generator is left
/// unchanged.
fn reduce_number(expr: &Expr, settings: &EvalSettings) -> Option<BigRational> {
    if let Some(value) = numeric_value(expr) {
        return Some(value);
    }
    let result = simplify_one(expr, settings).ok()?;
    numeric_value(&result)
}

/// The exact rational 1: the default step and the start of a one-bound range.
fn one() -> BigRational {
    BigRational::from_integer(BigInt::from(1))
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
