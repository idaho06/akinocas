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
//! warnings of the command calls the walk evaluates are collected in `remarks` — the channel
//! the expression form otherwise lacks — for the engine to hand to the output: a solve call's
//! warning, note and structured parameter warning, an optimization call's note, and the
//! warnings the generators' term simplifications collect (at most [`MAX_ADDED_WARNINGS`]
//! distinct ones per generator call). Simplify runs the walk in two phases (see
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

use acas_i18n::Text;
use std::collections::BTreeSet;

use acas_engine::{EngineError, EvalSettings, SimplifyOptions};
use acas_expr::ast::BinderRole;
use acas_expr::names::{is_command_function, is_list_generator, is_optimize_function};
use acas_expr::{Expr, Head, Name, build, substitute};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;

use super::optimize::Direction;
use super::simplify::{numeric_value, rational_literal};
use super::special_values::CallWarning;
use crate::context::{radian_settings, to_radians};

/// The most elements a generator may build: `vector` counts its range, `iterates` its terms.
pub(crate) const MAX_ELEMENTS: u64 = 1000;

/// The most distinct warnings one generator call (`vector`, `iterate`, `iterates`) adds to the
/// remarks: a generator over many values can produce one warning per value, and the output
/// names only the first few.
pub(crate) const MAX_ADDED_WARNINGS: usize = 3;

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
/// call's warning, note and parameter warning, an optimization call's note, a generator's term
/// warnings — which the expression form has no channel for; the engine hands them to the
/// operation's output.
#[derive(Default)]
pub(crate) struct Remarks {
    pub(crate) notes: Vec<Text>,
    pub(crate) warnings: Vec<Text>,
    /// The structured parameter warnings of the solve calls the walk evaluated; the engine
    /// formats them like a top-level solve's own.
    pub(crate) solve_warnings: Vec<SolveWarning>,
    /// Where the answers of those calls hold (see [`super::solve::SolveFindings`]).
    pub(crate) holds_where: Vec<Expr>,
}

/// The structured parameter warning of one solve call the walk evaluated, with whether that
/// solve had results — the `silent_over_cap` flag the engine's formatting takes for it.
pub(crate) struct SolveWarning {
    /// The warning as the special-values analysis built it.
    pub(crate) warning: CallWarning,
    /// Whether the solve call answered with results.
    pub(crate) had_results: bool,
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
        walk(expr, settings, mode, false, &mut Vec::new(), remarks)
    } else {
        Ok(expr.clone())
    }
}

/// `expr` with every `vector(..)`, `iterate(..)` and `iterates(..)` generator replaced by its value, inner ones
/// first, and every other command left as a call. These are the values the operand passes cannot
/// reach, since the engine's tree holds neither. The generators' warnings go to `warnings`.
pub(crate) fn evaluate_generators(
    expr: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<Expr, EngineError> {
    expr.try_map_bottom_up(|node| match node {
        Expr::Node(head, children) => {
            if let Head::Fn(name) = &head {
                let value = match name.as_str() {
                    name if is_value_generator(name) => {
                        eval_generator(name, &children, settings, EvalMode::Exact, warnings)?
                    }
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

/// Whether `name` is a generator whose call has a value of its own, unlike `solve`: the
/// ones [`eval_generator`] evaluates.
pub(crate) fn is_value_generator(name: &str) -> bool {
    matches!(name, "vector" | "iterate" | "iterates")
}

/// The value of the generator call `name` (`vector`, `iterate` or `iterates`); `None` leaves
/// the call as it is. The warnings of a call that has a value go to `warnings`, at most
/// [`MAX_ADDED_WARNINGS`] distinct ones: a generator over many values can produce one warning
/// per value, and the output names only the first few. `mode` matters to `iterates` alone.
fn eval_generator(
    name: &str,
    children: &[Expr],
    settings: &EvalSettings,
    mode: EvalMode,
    warnings: &mut Vec<Text>,
) -> Result<Option<Expr>, EngineError> {
    let mut collected = Vec::new();
    let value = match name {
        "vector" => eval_vector(children, settings, &mut collected)?,
        "iterate" => super::iterates::eval_iterate(children, settings, &mut collected)?,
        "iterates" => super::iterates::eval_iterates(children, settings, mode, &mut collected)?,
        _ => None,
    };
    if value.is_some() {
        let mut seen = BTreeSet::new();
        warnings.extend(
            collected
                .into_iter()
                .filter(|warning| seen.insert(warning.to_string()))
                .take(MAX_ADDED_WARNINGS),
        );
    }
    Ok(value)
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
/// shape does not fit — leaves the rebuilt call as it is. `bound` holds the variables the
/// enclosing binders and generators bind: a binder's body is walked with its variables pushed,
/// so a command call inside it sees them (a solve call reads them for its parameter warning).
fn walk(
    expr: &Expr,
    settings: &EvalSettings,
    mode: EvalMode,
    inside_command: bool,
    bound: &mut Vec<Name>,
    remarks: &mut Remarks,
) -> Result<Expr, EngineError> {
    let Expr::Node(head, children) = expr else {
        return Ok(expr.clone());
    };
    let child_inside_command =
        inside_command || matches!(head, Head::Fn(name) if is_command(name.as_str()));
    let mut walked = Vec::with_capacity(children.len());
    for (i, child) in children.iter().enumerate() {
        let depth = bound.len();
        if expr.binder_role(i) == Some(BinderRole::Body) {
            bound.extend(expr.bound_variables().into_iter().cloned());
        }
        walked.push(walk(
            child,
            settings,
            mode,
            child_inside_command,
            bound,
            remarks,
        )?);
        bound.truncate(depth);
    }
    let children = walked;
    let node = Expr::Node(head.clone(), children);
    let value = if let Expr::Node(Head::Fn(name), children) = &node {
        // Simplify's first phase keeps a `factor` call outside every command argument, so
        // the Simplify that follows sees an unknown function of its evaluated argument.
        if !inside_command && mode.defers_factor() && name.as_str() == "factor" {
            None
        } else {
            match name.as_str() {
                name if is_value_generator(name) => {
                    eval_generator(name, children, settings, mode, &mut remarks.warnings)?
                }
                "solve" => super::commands::eval_solve(children, settings, bound, remarks)?,
                "factor" => {
                    super::commands::eval_factor(children, settings, &mut remarks.warnings)?
                }
                "expand" => {
                    super::commands::eval_expand(children, settings, &mut remarks.warnings)?
                }
                extremum @ ("maximize" | "minimize") => super::optimize::eval(
                    children,
                    settings,
                    if extremum == "maximize" {
                        Direction::Maximize
                    } else {
                        Direction::Minimize
                    },
                    remarks,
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
/// [`evaluate_inner_binders`]). The warnings the elements' simplifications collect go to
/// `warnings`.
fn eval_vector(
    children: &[Expr],
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<Option<Expr>, EngineError> {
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
        return Err(EngineError::Unsupported(text!(
            "msg-engine-vector-step",
            "vector: the step is zero, so the range never ends"
        )));
    }
    let count = range_len(&a, &b, &step);
    if count.sign() != Sign::Plus {
        // A range that never reaches its bound has no elements.
        return Ok(Some(list_node(Vec::new())));
    }
    let count = capped_count(&count, "vector", Unit::Element)?;
    let Some(body) = evaluate_inner_binders(body, var, settings, warnings) else {
        return Ok(None);
    };
    let mut elements = Vec::with_capacity(count);
    let mut value = a.clone();
    for _ in 0..count {
        let substituted = substitute(&body, &[(Expr::Sym(var.clone()), rational_literal(&value))]);
        // The element is simplified, which evaluates the body at each
        // value (`x^1` folds to `x`), so the operation mapping over the list sees plain entries.
        elements.push(simplify_one(&substituted, settings, warnings)?);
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

/// What a generator counts.
#[derive(Clone, Copy)]
pub(crate) enum Unit {
    Element,
    Step,
}

/// A generator's `count` of `unit`s as a `usize`: an error naming `what` when it is past
/// [`MAX_ELEMENTS`]. The `Internal` branch cannot happen for a count of at most the cap.
pub(crate) fn capped_count(count: &BigInt, what: &str, unit: Unit) -> Result<usize, EngineError> {
    let (unit, id) = match unit {
        Unit::Element => ("element", "msg-engine-too-many-elements"),
        Unit::Step => ("step", "msg-engine-too-many-steps"),
    };
    if count > &BigInt::from(MAX_ELEMENTS) {
        let max = MAX_ELEMENTS;
        let english = format!("{what}: more than {max} {unit}s");
        return Err(EngineError::Unsupported(
            Text::new(id, english)
                .arg("name", what)
                .arg("max", max.to_string()),
        ));
    }
    usize::try_from(count).map_err(|_| {
        EngineError::Internal(format!(
            "{unit} count of at most {MAX_ELEMENTS} does not fit a usize"
        ))
    })
}

/// `expr` simplified with the default options (see [`super::simplify::simplify`]); the
/// simplification's warnings go to `warnings` — a caller with no channel for them passes a
/// throwaway vector.
pub(crate) fn simplify_one(
    expr: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Result<Expr, EngineError> {
    let (result, collected) =
        super::simplify::simplify_collect(expr, &SimplifyOptions::default(), settings)?;
    warnings.extend(collected);
    Ok(result)
}

/// `body` with every binder on `var` evaluated, walking bottom-up (children first): a node whose
/// head [`Head::is_binder`] and whose bound variable is `var` is replaced by its simplification
/// (see [`simplify_one`]), kept as rebuilt when that fails or is still a binder. The generators
/// call this on their body before substituting their value for `var`, because [`substitute`]
/// keeps `var` bound inside a binder and never reaches its body. `None` when a `diff`, `taylor`
/// or indefinite `int` on `var` stays: its result depends on `var`, so a substitution would
/// drop the value, and the generator call has to stay as it is. The simplifications' warnings
/// go to `warnings`.
pub(crate) fn evaluate_inner_binders(
    body: &Expr,
    var: &Name,
    settings: &EvalSettings,
    warnings: &mut Vec<Text>,
) -> Option<Expr> {
    let evaluated = body.map_bottom_up(|node| {
        let Expr::Node(head, ..) = &node else {
            return node;
        };
        if head.is_binder() && node.bound_variable() == Some(var) {
            simplify_one(&node, settings, warnings).unwrap_or(node)
        } else {
            node
        }
    });
    (!holds_open_binder(&evaluated, var)).then_some(evaluated)
}

/// Whether `expr` holds a `diff`, `taylor` or indefinite `int` on `var` that a value given to
/// `var` belongs to: one that is not inside the body of another binder of `var`.
pub(crate) fn holds_open_binder(expr: &Expr, var: &Name) -> bool {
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
    let result = simplify_one(&to_radians(expr, settings), &radian, &mut Vec::new()).ok()?;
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
