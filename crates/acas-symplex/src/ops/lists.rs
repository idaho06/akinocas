//! Evaluation of the command-valued expression forms: the list generator `vector` (the
//! `iterate`/`iterates` generators are in [`super::iterates`]), the solver `solve`, the
//! command functions `factor` and `expand` (the last three in [`super::commands`]), and the
//! optimization calls `maximize` and `minimize` (in [`super::optimize`]).
//!
//! The operations that work on an expression (Simplify, Expand, Factor, Approximate) run
//! [`evaluate`] on the request's expression first (see [`crate::engine`]), so a command is its
//! value by the time the operation maps over the expression: `vector` and `iterates` build
//! their literal list, `iterate` its one term, `solve` its list of solutions, `factor` /
//! `expand` their one result expression, and `maximize`/`minimize` their answer. The notes and
//! warnings of the `solve`, `maximize` and `minimize` calls the walk evaluates are collected in
//! `remarks` — the channel the expression form otherwise lacks — for the engine to hand to the
//! output. Simplify runs the walk in two phases (see
//! [`EvalMode::DeferFactor`]): its first phase keeps a `factor` call that sits outside every
//! command argument as a call, so the Simplify that follows treats it as an unknown function
//! of its simplified argument and keeps its value, and its second phase — after the Simplify,
//! on every result — evaluates what is left; Expand, Factor and Approximate run the one phase
//! that evaluates everything. Invariants: the walk is bottom-up, so a command inside another
//! command's argument is evaluated first; a binder inside a generator's body that binds the
//! generator's variable is evaluated before the generator's value is substituted for that
//! variable; a generator whose bounds or count do not reduce to exact numbers is left
//! unchanged; and a range's element count is computed exactly before anything is built, so a
//! range of more than [`MAX_ELEMENTS`] elements is refused without looping.
//! [`EvalMode::Approx`] and [`EvalMode::DeferFactorApprox`] change only the repeat test of a
//! count-less `iterates` (see [`super::iterates`]): under an approximate mode the terms are
//! compared rounded past the given digits, while every command's own value stays exact and the
//! operation maps over it afterwards.

use acas_engine::{EngineError, EvalSettings, SimplifyOptions};
use acas_expr::ast::BinderRole;
use acas_expr::names::{is_command_function, is_list_generator, is_optimize_function};
use acas_expr::{Expr, Head, Name, build, substitute};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::optimize::Direction;
use super::simplify::{joined_warnings, numeric_value, rational_literal};
use crate::context::{radian_settings, to_radians};

/// The most elements a generator may build: `vector` counts its range, `iterates` its terms.
pub(crate) const MAX_ELEMENTS: u64 = 1000;

/// How the operation that runs the walk evaluates.
#[derive(Clone, Copy, Debug)]
pub(crate) enum EvalMode {
    /// Evaluate every command call; terms compare structurally. Expand, Factor, Approximate
    /// and Simplify's second phase.
    Exact,
    /// Approximate: like [`EvalMode::Exact`], but a count-less `iterates` compares its terms
    /// rounded one digit beyond these many significant digits (see [`super::iterates`]).
    Approx(u32),
    /// Simplify's first phase: like [`EvalMode::Exact`], but a `factor` call that is not
    /// inside an argument of another command form stays a call (its arguments evaluated), so
    /// the Simplify that follows keeps its value; the second phase ([`EvalMode::Exact`])
    /// evaluates it, and that value is final.
    DeferFactor,
    /// Simplify's first phase under `Precision::Approximate`: like [`EvalMode::DeferFactor`],
    /// but a count-less `iterates` compares its terms rounded one digit beyond these many
    /// significant digits (see [`super::iterates`]).
    DeferFactorApprox(u32),
}

impl EvalMode {
    /// The significant digits an approximate mode compares `iterates` terms at, when the mode
    /// is an approximate one.
    pub(crate) fn approx_digits(self) -> Option<u32> {
        match self {
            EvalMode::Approx(digits) | EvalMode::DeferFactorApprox(digits) => Some(digits),
            EvalMode::Exact | EvalMode::DeferFactor => None,
        }
    }

    /// Whether the mode keeps a `factor` call outside every command argument as a call, for
    /// the Simplify that follows to evaluate.
    fn defers_factor(self) -> bool {
        matches!(self, EvalMode::DeferFactor | EvalMode::DeferFactorApprox(_))
    }
}

/// The notes and warnings the walk collects from the command calls it evaluates — a solve
/// call's warning and note, an optimization call's note — which the expression form has no
/// channel for; the engine hands them to the operation's output.
#[derive(Default)]
pub(crate) struct Remarks {
    pub(crate) notes: Vec<String>,
    pub(crate) warnings: Vec<String>,
}

impl Remarks {
    /// The collected warnings, joined into one text and taken out: they go on an answer whose
    /// warning the engine appends after the warnings it collects itself, and must not stay for
    /// the engine to add a second time.
    pub(crate) fn take_warnings(&mut self) -> Option<String> {
        joined_warnings(&std::mem::take(&mut self.warnings))
    }
}

/// Replaces every evaluable command node of `expr` by its value, walking bottom-up (children
/// first); every other node keeps its shape with its children evaluated. An expression with
/// no command is returned as it is, without rebuilding it. The notes and warnings of the
/// command calls the walk evaluates are collected in `remarks`.
pub(crate) fn evaluate(
    expr: &Expr,
    settings: &EvalSettings,
    mode: EvalMode,
    remarks: &mut Remarks,
) -> Result<Expr, EngineError> {
    if contains_command(expr) {
        walk(expr, settings, mode, false, remarks)
    } else {
        Ok(expr.clone())
    }
}

/// `expr` with every `vector(..)` and `iterate(..)` generator replaced by its value, inner ones
/// first, and every other command left as a call. These are the values the operand passes cannot
/// reach, since the engine's tree holds neither.
pub(crate) fn evaluate_generators(
    expr: &Expr,
    settings: &EvalSettings,
) -> Result<Expr, EngineError> {
    expr.try_map_bottom_up(|node| match node {
        Expr::Node(head, children) => {
            if let Head::Fn(name) = &head {
                let value = match name.as_str() {
                    "vector" => eval_vector(&children, settings)?,
                    "iterate" => super::iterates::eval_iterate(&children, settings)?,
                    _ => None,
                };
                if let Some(value) = value {
                    return Ok(value);
                }
            }
            Ok(Expr::Node(head, children))
        }
        leaf => Ok(leaf),
    })
}

/// Whether `expr` has a list generator or command function node anywhere.
pub(crate) fn contains_command(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Node(Head::Fn(name), _) if is_command(name.as_str())))
}

/// Whether `name` is one of the command-valued built-ins this module evaluates.
fn is_command(name: &str) -> bool {
    is_list_generator(name) || is_command_function(name) || is_optimize_function(name)
}

/// The recursive worker of [`evaluate`]: `inside_command` says whether `expr` sits inside an
/// argument of a command form, which is where a `factor` call is still evaluated in Simplify's
/// first phase — only a `factor` outside every command argument is kept as a call there. A
/// command call goes to its evaluator with its evaluated arguments and `remarks`; `None` — the
/// shape does not fit — leaves the rebuilt call as it is.
fn walk(
    expr: &Expr,
    settings: &EvalSettings,
    mode: EvalMode,
    inside_command: bool,
    remarks: &mut Remarks,
) -> Result<Expr, EngineError> {
    let Expr::Node(head, children) = expr else {
        return Ok(expr.clone());
    };
    let child_inside_command =
        inside_command || matches!(head, Head::Fn(name) if is_command(name.as_str()));
    let children = children
        .iter()
        .map(|child| walk(child, settings, mode, child_inside_command, remarks))
        .collect::<Result<Vec<_>, EngineError>>()?;
    let node = Expr::Node(head.clone(), children);
    let value = if let Expr::Node(Head::Fn(name), children) = &node {
        // Simplify's first phase keeps a `factor` call outside every command argument, so
        // the Simplify that follows sees an unknown function of its evaluated argument.
        if !inside_command && mode.defers_factor() && name.as_str() == "factor" {
            None
        } else {
            match name.as_str() {
                "vector" => eval_vector(children, settings)?,
                "iterate" => super::iterates::eval_iterate(children, settings)?,
                "iterates" => super::iterates::eval_iterates(children, settings, mode)?,
                "solve" => super::commands::eval_solve(children, settings, remarks)?,
                "factor" => super::commands::eval_factor(children, settings)?,
                "expand" => super::commands::eval_expand(children, settings)?,
                "maximize" => super::optimize::eval(
                    children,
                    settings,
                    Direction::Maximize,
                    &mut remarks.notes,
                )?,
                "minimize" => super::optimize::eval(
                    children,
                    settings,
                    Direction::Minimize,
                    &mut remarks.notes,
                )?,
                _ => None,
            }
        }
    } else {
        None
    };
    Ok(value.unwrap_or(node))
}

// ---------------------------------------------------------------- vector

/// `vector(e, k, a, b, step)`, `vector(e, k, a, b)` (step 1) and `vector(e, k, n)` (`a = 1`,
/// `b = n`, and `n` an integer): the list of `e` with `k` at `a, a + step, …` while not past
/// `b`; the empty list `[]` when the range never reaches `b`. `None` — the call stays
/// unchanged — when the arguments have another shape or a bound or step does not reduce to an
/// exact number. A binder inside `e` that binds `k` is evaluated once before the loop (see
/// [`evaluate_inner_binders`]).
fn eval_vector(children: &[Expr], settings: &EvalSettings) -> Result<Option<Expr>, EngineError> {
    let [body, var, rest @ ..] = children else {
        return Ok(None);
    };
    let Expr::Sym(var) = var else {
        return Ok(None);
    };
    let Some((a, b, step)) = reduce_bounds(rest, settings) else {
        return Ok(None);
    };
    if step.numer().sign() == Sign::NoSign {
        return Err(EngineError::Unsupported(
            "vector: the step is zero, so the range never ends".to_owned(),
        ));
    }
    let count = range_len(&a, &b, &step);
    if count.sign() != Sign::Plus {
        // A range that never reaches its bound has no elements.
        return Ok(Some(list_node(Vec::new())));
    }
    let count = capped_count(&count, "vector", "element")?;
    let Some(body) = evaluate_inner_binders(body, var, settings) else {
        return Ok(None);
    };
    let mut elements = Vec::with_capacity(count);
    let mut value = a.clone();
    for _ in 0..count {
        let substituted = substitute(&body, &[(Expr::Sym(var.clone()), rational_literal(&value))]);
        // The element is simplified, which evaluates the body at each
        // value (`x^1` folds to `x`), so the operation mapping over the list sees plain entries.
        elements.push(simplify_one(&substituted, settings)?);
        value += &step;
    }
    Ok(Some(list_node(elements)))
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

// ---------------------------------------------------------------- helpers

/// A generator's `count` of `unit`s (elements or steps) as a `usize`: an error naming `what`
/// when it is past [`MAX_ELEMENTS`]. The `Internal` branch cannot happen for a count of at
/// most the cap.
pub(crate) fn capped_count(count: &BigInt, what: &str, unit: &str) -> Result<usize, EngineError> {
    if count > &BigInt::from(MAX_ELEMENTS) {
        return Err(EngineError::Unsupported(format!(
            "{what}: more than {MAX_ELEMENTS} {unit}s"
        )));
    }
    usize::try_from(count).map_err(|_| {
        EngineError::Internal(format!(
            "{unit} count of at most {MAX_ELEMENTS} does not fit a usize"
        ))
    })
}

/// `expr` simplified with the default options (see [`super::simplify::simplify`]); the warning
/// the simplification collects is dropped — no caller has a channel for it.
pub(crate) fn simplify_one(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let (result, _) = super::simplify::simplify(expr, &SimplifyOptions::default(), settings)?;
    Ok(result)
}

/// `body` with every binder on `var` evaluated, walking bottom-up (children first): a node whose
/// head [`Head::is_binder`] and whose bound variable is `var` is replaced by its simplification
/// (see [`simplify_one`]), kept as rebuilt when that fails or is still a binder. The generators
/// call this on their body before substituting their value for `var`, because [`substitute`]
/// keeps `var` bound inside a binder and never reaches its body. `None` when a `diff`, `taylor`
/// or indefinite `int` on `var` stays: its result depends on `var`, so a substitution would
/// drop the value, and the generator call has to stay as it is.
pub(crate) fn evaluate_inner_binders(
    body: &Expr,
    var: &Name,
    settings: &EvalSettings,
) -> Option<Expr> {
    let evaluated = body.map_bottom_up(|node| {
        let Expr::Node(head, ..) = &node else {
            return node;
        };
        if head.is_binder() && node.bound_variable() == Some(var) {
            simplify_one(&node, settings).unwrap_or(node)
        } else {
            node
        }
    });
    (!holds_open_binder(&evaluated, var)).then_some(evaluated)
}

/// Whether `expr` holds a `diff`, `taylor` or indefinite `int` on `var` that a value given to
/// `var` belongs to: one that is not inside the body of another binder of `var`.
fn holds_open_binder(expr: &Expr, var: &Name) -> bool {
    let Expr::Node(head, children) = expr else {
        return false;
    };
    let binds = expr.bound_variables().contains(&var);
    let open =
        matches!(head, Head::Diff | Head::Taylor) || *head == Head::Integral && children.len() == 2;
    binds && open
        || children.iter().enumerate().any(|(i, child)| {
            let hidden = binds && expr.binder_role(i) == Some(BinderRole::Body);
            !hidden && holds_open_binder(child, var)
        })
}

/// The exact value of `expr` reduced to a literal number: `expr` read as a literal (see
/// [`super::simplify::numeric_value`]) first, then its radians form (see [`to_radians`])
/// simplified with the default options under radian settings (see [`simplify_one`]) and read
/// as a literal. `None` when it does not reduce to a number — a symbol, a non-numeric
/// expression, a failed simplification — in which case the caller leaves the call unchanged.
/// Shared with the integer pass (see [`super::integers`]), which rejects an argument holding a
/// variable before calling this.
pub(crate) fn reduce_number(expr: &Expr, settings: &EvalSettings) -> Option<BigRational> {
    if let Some(value) = numeric_value(expr) {
        return Some(value);
    }
    let radian = radian_settings(settings);
    let result = simplify_one(&to_radians(expr, settings), &radian).ok()?;
    numeric_value(&result)
}

/// The exact rational 1: the default step and the start of a one-bound range.
fn one() -> BigRational {
    BigRational::from_integer(BigInt::from(1))
}

/// The list of `elements` as a node: a `Matrix` when every element is itself a `Vector` of the
/// same length (≥ 1), else a `Vector`.
pub(crate) fn list_node(elements: Vec<Expr>) -> Expr {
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
