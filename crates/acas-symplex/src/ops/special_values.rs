//! Warnings for the matrix calls whose answer is the one for general parameter values.
//!
//! The calls of [`GENERIC_CALLS`] evaluate a matrix holding parameters to its value for general
//! parameter values — its pivots are taken to be nonzero, which a special value can break. This
//! module looks at every such call in the expression as asked and works out what to warn about:
//! the values of a parameter where the answer can differ, the condition on the parameters where
//! it can, or — when neither can be said — that special values can differ at all.
//!
//! The theory: for a matrix `M` of generic rank `r`, one nonzero `r`×`r` minor `D` is enough —
//! the rank can only drop where `D = 0`. The independent columns are the pivots of `rref(M)`,
//! the independent rows the pivots of `rref(transpose(M))`. With one parameter each candidate
//! equation is solved (through [`crate::ops::solve`], so the request's declarations apply) and
//! every value is checked exactly: the value is named only when the check there proves the
//! answer changes, or cannot prove it does not. With several parameters, or a candidate that
//! cannot be solved completely, the condition itself is named. The analysis never fails the
//! request: any error, and any matrix above the size caps, falls back to the general wording.
//!
//! A linear system `solve` answers with its generic solution carries the same kind of warning
//! (see [`solve_warning`]). When `linsolve` answers Inconsistent for general parameter values,
//! the augmented matrix `[A|b]` takes the role of the matrix — a value where the system is
//! solvable after all drops its rank, so the pivot minor's roots hold every solvable value,
//! and each candidate is checked by solving the system substituted at the value. When it
//! answers a solution, the coefficient matrix takes the role instead: a value where it loses
//! rank while every printed result stays defined is one the answer hides, and the factors a
//! result's denominator already shows are removed from the minor first. That path stays silent
//! where nothing exact can be said — any error, the size caps, no parameter in the coefficient
//! matrix — rather than fall back to the general wording.
//!
//! Where `linsolve` refuses the system — a nonlinear equation — neither linear path reads it,
//! and the common-factor rule takes over (see [`common_factor_kind`]): the numerator of the
//! equation's `lhs - rhs` is factored, and every factor that holds a parameter and no unknown
//! is a case where the equation is 0 = 0 for every value of the unknown, so the printed answer
//! — or an empty one — can differ there. A factor holding no parameter says nothing, one
//! holding an unknown belongs to the solution condition rather than such a case, and one no
//! parameter value can make vanish stays silent. The values or the condition are named as in
//! the linear paths, and any error means no warning.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::ast::BinderRole;
use acas_expr::build::{eq, int};
use acas_expr::{Expr, Head, Name};
use symplex::context::Context;
use symplex::expr::{Ex, ExprType};
use symplex::matrix::Matrix;
use symplex::polysys::{LinearSolution, linsolve};

use super::conditions::same_zeros;
use crate::context::{free_names, from_ex, math, new_context, to_ex};
use crate::ops::declared::{complex_for, holds_symbol};
use crate::ops::evaluate_operands;
use crate::ops::matrix::{is_matrix, matrix_arg};
use crate::ops::simplify::numeric_value;
use crate::ops::solve::{
    GENERIC_CALLS, Gate, PERIODIC_WARNING, SystemAnalysis, SystemInput, run as solve_run,
};
use crate::present::present;

/// The largest matrix the analysis reads in either direction; above it the work is not bounded
/// well enough, so the warning falls back to the general wording.
const MAX_SIZE: usize = 6;

/// The largest square matrix whose eigenvectors are analyzed: the eigenvalue work grows much
/// faster than the elimination the other calls need.
const MAX_EIGEN_SIZE: usize = 4;

/// The most parameters the analysis takes on. A condition in more of them is too long to print,
/// and finding it costs as much again as the answer itself, or more.
const MAX_PARAMETERS: usize = 6;

/// The most entries holding a parameter in a matrix of several parameters whose shorter side
/// is [`DENSE_SIDE`] or more. A minor of a denser one is too long to print.
const MAX_DENSE_ENTRIES: usize = 8;

/// The shorter side from which [`MAX_DENSE_ENTRIES`] applies.
const DENSE_SIDE: usize = 4;

/// The most `r`×`r` minors enumerated on a symbolic matrix (the check that some minor never
/// vanishes); above it the check is skipped rather than run unbounded.
const MAX_SYMBOLIC_MINORS: usize = 40;

/// The most minors enumerated on a substituted (constant) matrix; within [`MAX_SIZE`] the most
/// there can be is `C(6,3)² = 400`.
const MAX_MINORS: usize = 500;

/// One call's warning, as structured data: the engine formats it, converting values and
/// conditions back to the session's angle unit first.
pub(crate) struct CallWarning {
    /// The call's name (`rank`, `nullspace`, `row_reduce`, `eigenvectors`, `solve`).
    pub(crate) call: String,
    /// The parameters of the call's argument, in name order.
    pub(crate) parameters: Vec<String>,
    /// What the warning names.
    pub(crate) kind: Kind,
}

/// What a warning names: the values to check, the condition it can differ only under, or
/// neither (the general wording).
pub(crate) enum Kind {
    /// The values to check: `check a = 1 separately`. Produced only for one parameter, whose
    /// name is in [`CallWarning::parameters`].
    Values(Vec<Expr>),
    /// One condition per candidate: `it can differ only where … = 0`.
    Condition(Vec<Expr>),
    /// `special values can differ`.
    General,
}

/// One candidate condition: an expression that must vanish for the answer to change.
struct Candidate {
    /// The side solved as `= 0`.
    equation: Expr,
    /// The side printed in the condition (the numerator).
    condition: Expr,
    /// The numerator, to tell a condition apart from its negation.
    numerator: Ex,
}

/// The generic result of the call, from which the value check of [`one_parameter`] is built.
enum GenericResult {
    /// `row_reduce` and `nullspace`: the entries of the generic result; empty for `rank`,
    /// whose answer is a number, never undefined at a value.
    Entries(Vec<Ex>),
    /// `eigenvectors`: the (eigenvalue, multiplicity, basis) groups.
    Eigen(Vec<(Ex, usize, Vec<Matrix>)>),
}

/// The warnings for every call of [`GENERIC_CALLS`] in `asked` whose argument holds a variable.
/// `asked` is the expression as asked, before the operand passes replace the calls by their
/// values; each call's argument is evaluated here instead. A call whose argument mentions a
/// variable bound around it is left alone — its matrix changes with every value the binder
/// runs through, so there is no one general answer to warn about — and so is a call whose
/// argument holds no variable at all, and a call in a `piecewise` branch no condition can
/// select (see [`collect_piecewise_calls`]).
pub(crate) fn warnings(asked: &Expr, settings: &EvalSettings) -> Vec<CallWarning> {
    let mut found = Vec::new();
    collect_calls(asked, &mut Vec::new(), &mut found, settings);
    let mut warnings = Vec::new();
    for (call, arg, bound) in found {
        // A variable bound around the call occurs in the argument: no single general answer.
        if arg.any(|node| matches!(node, Expr::Sym(name) if bound.contains(&name))) {
            continue;
        }
        let parameters: Vec<String> = free_names(arg).into_iter().map(str::to_owned).collect();
        if parameters.is_empty() {
            continue;
        }
        if let Some(kind) = analyze(call, arg, &parameters, settings) {
            warnings.push(CallWarning {
                call: call.to_owned(),
                parameters,
                kind,
            });
        }
    }
    warnings
}

/// The warning of a `solve` answered for general parameter values, handed over by
/// [`crate::ops::solve::run_with_analysis`]. An empty answer (`results` empty) warns where
/// the system is solvable after all — the augmented matrix loses rank there — and falls back
/// to the general wording on any error or the size caps. An answered system warns where the
/// coefficient matrix loses rank while every printed result stays defined, so the answer hides
/// the value; a value already visible in a result's denominator is not warned about. The
/// answered path never falls back to the general wording: any error and the size caps stay
/// silent.
/// Where `linsolve` refuses the system — a nonlinear equation — neither linear path reads it,
/// and the common-factor rule takes over (see [`common_factor_kind`]), so an equation gets at
/// most one of these warnings.
/// `results` are the printed results as the engine reads them at the warning point, simplified
/// relations `unknown = value` or vectors of them. `None` when there is nothing to warn about:
/// no parameter, a `linsolve` answer that does not match the answer's shape, or no candidate
/// value that changes the answer.
pub(crate) fn solve_warning(
    analysis: &SystemAnalysis,
    results: &[Expr],
    settings: &EvalSettings,
) -> Option<CallWarning> {
    let input = &analysis.input;
    if input.parameters.is_empty() {
        return None;
    }
    let kind = match (is_solvable(analysis), results.is_empty()) {
        (None, _) => common_factor_kind(input, settings),
        (Some(false), true) => analyze_system(input, settings).unwrap_or(Some(Kind::General)),
        (Some(true), false) => {
            // Without a parameter in the coefficient matrix no value can change its rank.
            let m = coefficient_matrix(input).ok()?;
            if m.iter()
                .all(|entry| !holds_parameter(entry, &input.parameters))
            {
                return None;
            }
            analyze_solved_system(input, &m, results, settings)
                .ok()
                .flatten()
        }
        // A solvable system with no answer, or an inconsistent one with an answer, has
        // nothing exact to say.
        (Some(_), _) => None,
    };
    let kind = kind.and_then(|kind| defined_only(input, kind));
    kind.map(|kind| CallWarning {
        call: "solve".to_owned(),
        parameters: input.parameters.clone(),
        kind,
    })
}

/// `kind` without what lies only where the typed equations are undefined (see
/// [`SystemInput::excluded`]), which leaves nothing to check; `None` when nothing is left.
fn defined_only(input: &SystemInput, kind: Kind) -> Option<Kind> {
    if input.excluded.is_empty() {
        return Some(kind);
    }
    let undefined = |value: &Expr| {
        let [parameter] = input.parameters.as_slice() else {
            return false;
        };
        let Ok(value) = to_ex(&input.ctx, value) else {
            return false;
        };
        let parameter = input.ctx.symbol(parameter);
        input
            .excluded
            .iter()
            .any(|ex| ex.subs(&parameter, &value).simplify().is_zero() == Some(true))
    };
    let named = |condition: &Expr| {
        to_ex(&input.ctx, condition)
            .is_ok_and(|condition| input.excluded.iter().any(|ex| same_zeros(&condition, ex)))
    };
    let kept = |mut exprs: Vec<Expr>, drop: &dyn Fn(&Expr) -> bool| {
        exprs.retain(|expr| !drop(expr));
        (!exprs.is_empty()).then_some(exprs)
    };
    match kind {
        Kind::Values(values) => kept(values, &undefined).map(Kind::Values),
        Kind::Condition(conditions) => kept(conditions, &named).map(Kind::Condition),
        Kind::General => Some(Kind::General),
    }
}

/// Whether `linsolve` answers the handed-over system with a solution (`true`) or Inconsistent
/// (`false`), `None` when it refuses it, as for a nonlinear one. The operation hands over its
/// own answer where it ran `linsolve`; a single equation runs none, so it runs here, with the
/// unknowns reversed as the operation passes them (see [`SystemInput::reversed_var_exs`]).
fn is_solvable(analysis: &SystemAnalysis) -> Option<bool> {
    let input = &analysis.input;
    match analysis.gate {
        Gate::Inconsistent => Some(false),
        Gate::Solved => Some(true),
        Gate::Untried => match linsolve(&input.equations, &input.reversed_var_exs()) {
            Ok(LinearSolution::Inconsistent) => Some(false),
            Ok(LinearSolution::Unique(_) | LinearSolution::Parametric { .. }) => Some(true),
            _ => None,
        },
    }
}

/// The atomic multiplicative factors of `ex`, collected from its factored form: the factors of
/// a product, the base of a power with a positive integer exponent, and `ex` itself otherwise.
/// A sum is one factor — only a product splits.
fn collect_factors(ex: &Ex, factors: &mut Vec<Ex>) {
    match ex.expr_type() {
        ExprType::Mul => {
            for arg in ex.args() {
                collect_factors(&arg, factors);
            }
        }
        ExprType::Pow => {
            let args = ex.args();
            if let [base, exponent] = args.as_slice()
                && exponent.is_integer() == Some(true)
                && exponent.is_positive() == Some(true)
            {
                collect_factors(base, factors);
                return;
            }
            factors.push(ex.clone());
        }
        _ => factors.push(ex.clone()),
    }
}

/// The common-factor rule for a system the linear analysis does not read — `linsolve` refuses
/// it, as for a nonlinear equation. Factor the numerator of each equation's `lhs - rhs`: every
/// factor that holds a parameter and no unknown is a case where the equation is 0 = 0 for
/// every value of the unknown, so the answer can differ there. A factor holding no parameter
/// says nothing, one holding an unknown is part of the solution condition rather than such a
/// case, and one no parameter value can make vanish — a factor the request's declarations
/// keep from zero, as `a > 0` does, or `a^2 + 1` over the reals — stays silent (see
/// [`drop_fixed_factors`]). With one parameter the values are named (see
/// [`common_factor_values`]); with several, the condition. Any error means no warning.
fn common_factor_kind(input: &SystemInput, settings: &EvalSettings) -> Option<Kind> {
    let mut candidates: Vec<Candidate> = Vec::new();
    for equation in &input.equations {
        let (numerator, _) = equation.simplify().as_numer_denom();
        let mut factors: Vec<Ex> = Vec::new();
        collect_factors(&numerator.factor_all(), &mut factors);
        for factor in factors {
            if holds_parameter(&factor, &input.parameters)
                && !holds_parameter(&factor, &input.unknowns)
                && factor.is_zero() != Some(false)
            {
                push_candidate(&mut candidates, &factor).ok()?;
            }
        }
    }
    if candidates.is_empty() {
        return None;
    }
    // Name the conditions in a deterministic order, whatever order the factoring gave.
    candidates.sort_by(|a, b| {
        acas_expr::print_canonical(&a.condition).cmp(&acas_expr::print_canonical(&b.condition))
    });
    match &input.parameters[..] {
        [parameter] => common_factor_values(input, parameter, settings, &candidates),
        _ => condition_form(&candidates),
    }
}

/// The one-parameter path of the common-factor rule: solve each candidate factor for the
/// parameter and keep the values where every equation vanishes identically, so every value of
/// the unknown is a solution there. The value collection is the one every one-parameter
/// analysis shares (see [`collect_values`]); a candidate that cannot be solved completely, or
/// a value in radicals, switches the warning to the condition form.
fn common_factor_values(
    input: &SystemInput,
    parameter: &str,
    settings: &EvalSettings,
    candidates: &[Candidate],
) -> Option<Kind> {
    let Some(values) = collect_values(parameter, settings, candidates) else {
        return condition_form(candidates);
    };
    let parameter_ex = input.ctx.symbol(parameter);
    kept_values(&input.ctx, values, |value_ex| {
        Ok(common_factor_keeps(
            &input.equations,
            &parameter_ex,
            value_ex,
        ))
    })
    .ok()
    .flatten()
}

/// Whether the value stays for the common-factor rule: every equation substituted at the
/// value vanishes identically, so every value of the unknown solves the system there. A value
/// is dropped only where an equation is certainly nonzero; an undecided check keeps it.
fn common_factor_keeps(equations: &[Ex], parameter_ex: &Ex, value_ex: &Ex) -> bool {
    equations
        .iter()
        .all(|equation| equation.subs(parameter_ex, value_ex).simplify().is_zero() != Some(false))
}

/// Every call of [`GENERIC_CALLS`] in `expr`, pre-order, with its argument and the variables
/// bound around it — the walk mirrors [`acas_expr::free_variable_names`], so a binder's body is
/// walked with its variable bound and a declaration's domain words are never walked. A
/// `piecewise` call walks only what its conditions can still select (see
/// [`collect_piecewise_calls`]).
pub(crate) fn collect_calls<'a>(
    expr: &'a Expr,
    bound: &mut Vec<&'a Name>,
    found: &mut Vec<(&'a str, &'a Expr, Vec<&'a Name>)>,
    settings: &EvalSettings,
) {
    let Expr::Node(head, children) = expr else {
        return;
    };
    if *head == Head::Declare {
        if let Some(first) = children.first() {
            collect_calls(first, bound, found, settings);
        }
        return;
    }
    if super::piecewise::is_piecewise_head(head) {
        collect_piecewise_calls(children, bound, found, settings);
        return;
    }
    if let Head::Fn(name) = head
        && GENERIC_CALLS.contains(&name.as_str())
        && let [arg] = children.as_slice()
    {
        found.push((name.as_str(), arg, bound.clone()));
    }
    for (i, child) in children.iter().enumerate() {
        match expr.binder_role(i) {
            Some(BinderRole::BoundVariable | BinderRole::Direction) => {}
            Some(BinderRole::Body) => {
                let depth = bound.len();
                bound.extend(expr.bound_variables());
                collect_calls(child, bound, found, settings);
                bound.truncate(depth);
            }
            Some(BinderRole::Outside) | None => collect_calls(child, bound, found, settings),
        }
    }
}

/// The calls of a `piecewise` node's arguments: the conditions decided in order, a false one
/// ruling out its value, a true one selecting its value and ruling out every later condition
/// and value, an undecided one keeping its value and everything after it in play. A condition
/// in play is walked too — a matrix call in it can decide the selection.
fn collect_piecewise_calls<'a>(
    args: &'a [Expr],
    bound: &mut Vec<&'a Name>,
    found: &mut Vec<(&'a str, &'a Expr, Vec<&'a Name>)>,
    settings: &EvalSettings,
) {
    let (pairs, otherwise) = args.as_chunks::<2>();
    for (i, [value, condition]) in pairs.iter().enumerate() {
        collect_calls(condition, bound, found, settings);
        match super::piecewise::decide(condition, settings) {
            Some(true) => {
                collect_calls(value, bound, found, settings);
                return;
            }
            Some(false) => {}
            None => {
                collect_calls(value, bound, found, settings);
                for arg in &args[2 * i + 2..] {
                    collect_calls(arg, bound, found, settings);
                }
                return;
            }
        }
    }
    // Every condition decided false: the unpaired final value is the selected one.
    if let [otherwise] = otherwise {
        collect_calls(otherwise, bound, found, settings);
    }
}

/// Whether the analysis of `m` with `parameters` parameters falls back to the general
/// wording: above the size caps, or a dense matrix of several parameters whose minor is too
/// long to print.
fn over_caps(m: &Matrix, parameters: usize) -> bool {
    let (nrows, ncols) = m.shape();
    if nrows > MAX_SIZE || ncols > MAX_SIZE || parameters > MAX_PARAMETERS {
        return true;
    }
    parameters > 1
        && nrows.min(ncols) >= DENSE_SIDE
        && m.iter()
            .filter(|entry| !entry.free_symbols().is_empty())
            .count()
            > MAX_DENSE_ENTRIES
}

/// The analysis of one call: evaluate the argument, read it as a matrix, and work out the
/// warning. An argument that does not evaluate to a readable matrix keeps the call as typed, so
/// there is no warning; any error after that falls back to the general wording.
fn analyze(call: &str, arg: &Expr, parameters: &[String], settings: &EvalSettings) -> Option<Kind> {
    // The operation itself says what its evaluation warns about.
    let mut unused = Vec::new();
    let evaluated = match evaluate_operands(arg, &[], settings, false, &mut unused) {
        Ok(evaluated) => evaluated,
        Err(_) => return Some(Kind::General),
    };
    if !is_matrix(&evaluated) {
        return None;
    }
    let (_, m, is_vector) = match matrix_arg(&evaluated, settings) {
        Ok(parts) => parts,
        Err(_) => return None,
    };
    let (nrows, ncols) = m.shape();
    if over_caps(&m, parameters.len()) {
        return Some(Kind::General);
    }
    if call == "eigenvectors" {
        // A vector or a rectangular matrix is a math error for the call itself.
        if is_vector || nrows != ncols {
            return None;
        }
        if nrows > MAX_EIGEN_SIZE {
            return Some(Kind::General);
        }
    }
    match analyze_matrix(call, &m, parameters, settings) {
        Ok(analysis) => analysis,
        Err(_) => Some(Kind::General),
    }
}

/// The analysis of one call on its matrix: the candidates, then the values or the condition.
fn analyze_matrix(
    call: &str,
    m: &Matrix,
    parameters: &[String],
    settings: &EvalSettings,
) -> Result<Option<Kind>, EngineError> {
    let (rref, pivots) = m.rref();
    let rank = pivots.len();
    if rank == 0 {
        // The zero matrix has nowhere to drop.
        return Ok(None);
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    // The minor at the independent rows and columns: the rank can only drop where it vanishes.
    // The eigenvectors do not depend on the rank of `M` itself, only on that of each `M - λ*I`.
    if call != "eigenvectors" {
        push_pivot_minor(&mut candidates, m, &pivots)?;
    }
    // The generic result, for the denominator candidates and the value checks.
    let generic = match call {
        // By Cramer's rule the denominators of a reduced form divide the minor above, so they
        // add no candidate of their own.
        "row_reduce" => GenericResult::Entries(rref.iter().cloned().collect()),
        "nullspace" => {
            let basis = m.nullspace();
            let entries: Vec<Ex> = basis
                .iter()
                .flat_map(|vector| vector.iter().cloned())
                .collect();
            GenericResult::Entries(entries)
        }
        "eigenvectors" => {
            let groups = m.eigenvects().map_err(super::matrix::eigen_error)?;
            // Eigenvalues in radicals or RootOf make the checking expensive: no values then.
            for (value, _, _) in &groups {
                if holds_radical(&from_ex(value)?) {
                    return Ok(Some(Kind::General));
                }
            }
            for (value, _, basis) in &groups {
                push_denominator(&mut candidates, value)?;
                push_denominators(
                    &mut candidates,
                    basis.iter().flat_map(|vector| vector.iter()),
                )?;
            }
            // Two eigenvalues become equal.
            for i in 0..groups.len() {
                for j in i + 1..groups.len() {
                    let difference = (&groups[i].0 - &groups[j].0).simplify();
                    push_candidate(&mut candidates, &difference)?;
                }
            }
            // The minor of each M - λ*I: the eigenspace can only grow where it vanishes.
            let eye = Matrix::identity(&m.context(), m.shape().0).map_err(math)?;
            for (value, _, _) in &groups {
                let shifted = m.sub(&eye.scale(value)).map_err(math)?;
                let (_, shifted_pivots) = shifted.rref();
                if shifted_pivots.is_empty() {
                    continue;
                }
                push_pivot_minor(&mut candidates, &shifted, &shifted_pivots)?;
            }
            GenericResult::Eigen(groups)
        }
        _ => GenericResult::Entries(Vec::new()),
    };
    let keep = |parameter_ex: &Ex, value_ex: &Ex, substituted: &Matrix| match &generic {
        GenericResult::Eigen(groups) => {
            keep_eigen_value(groups, parameter_ex, value_ex, substituted)
        }
        GenericResult::Entries(entries) => {
            keep_value(rank, entries, parameter_ex, value_ex, substituted)
        }
    };
    values_or_condition(call, m, rank, parameters, settings, &candidates, keep)
}

/// The shared tail of the analyses: with one parameter, solve each candidate and keep the
/// values `keep` accepts; with several, name the condition.
fn values_or_condition(
    call: &str,
    m: &Matrix,
    rank: usize,
    parameters: &[String],
    settings: &EvalSettings,
    candidates: &[Candidate],
    keep: impl Fn(&Ex, &Ex, &Matrix) -> Result<bool, EngineError>,
) -> Result<Option<Kind>, EngineError> {
    match parameters {
        [parameter] => one_parameter(call, m, rank, parameter, settings, candidates, keep),
        _ => matrix_condition_form(call, m, rank, candidates),
    }
}

/// The analysis of one solve request on its built system: the augmented matrix, the size
/// caps, the pivot-minor candidates, then the values or the condition — the same shape as
/// the matrix calls' [`analyze_matrix`].
fn analyze_system(
    input: &SystemInput,
    settings: &EvalSettings,
) -> Result<Option<Kind>, EngineError> {
    let m = augmented_matrix(input)?;
    if over_caps(&m, input.parameters.len()) {
        return Ok(Some(Kind::General));
    }
    let (_, pivots) = m.rref();
    let rank = pivots.len();
    if rank == 0 {
        // The zero matrix has nowhere to drop.
        return Ok(None);
    }
    // The minor at the independent rows and columns: the system is inconsistent for general
    // values, so rank A < rank [A|b] there, and a value where the system is solvable after
    // all drops the rank of [A|b] — every solvable value is a root of this minor.
    let mut candidates: Vec<Candidate> = Vec::new();
    push_pivot_minor(&mut candidates, &m, &pivots)?;
    let reversed = input.reversed_var_exs();
    let keep = |parameter_ex: &Ex, value_ex: &Ex, _substituted: &Matrix| {
        Ok(keep_solve_value(
            &input.equations,
            &reversed,
            parameter_ex,
            value_ex,
        ))
    };
    values_or_condition(
        "solve",
        &m,
        rank,
        &input.parameters,
        settings,
        &candidates,
        keep,
    )
}

/// The analysis of one solved solve request on its coefficient matrix `m`: the size caps, the
/// pivot-minor candidate with the results' denominator factors removed, then the values or the
/// condition — the same shape as the inconsistent path's [`analyze_system`]. The rank that a
/// special value can drop here is the coefficient matrix's: the augmented matrix loses rank
/// only where the system turns inconsistent, which an answered system is not.
fn analyze_solved_system(
    input: &SystemInput,
    m: &Matrix,
    results: &[Expr],
    settings: &EvalSettings,
) -> Result<Option<Kind>, EngineError> {
    if over_caps(m, input.parameters.len()) {
        return Ok(None);
    }
    let (_, pivots) = m.rref();
    let rank = pivots.len();
    if rank == 0 {
        // The zero matrix has nowhere to drop.
        return Ok(None);
    }
    // The pivot minor's numerator, without the factors no parameter value can make vanish.
    let (numerator, _) = pivot_minor_at(m, &pivots)?.as_numer_denom();
    let movable = drop_fixed_factors(&numerator, &input.parameters);
    if !holds_parameter(&movable, &input.parameters) {
        return Ok(None);
    }
    // The printed results' values, for the denominator factors and the definedness check.
    let values = result_values(&input.ctx, results)?;
    let denominators: Vec<Ex> = values
        .iter()
        .map(|value| value.simplify().as_numer_denom().1)
        .collect();
    let reduced = remove_shared_factors(&movable, &denominators, &input.parameters);
    // Every special value may show in a denominator; and the pivot minor vanishing is not
    // enough where another minor never does.
    if !holds_parameter(&reduced, &input.parameters) || some_minor_never_vanishes(m, rank)? {
        return Ok(None);
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    push_candidate(&mut candidates, &reduced)?;
    let keep = |parameter_ex: &Ex, value_ex: &Ex, substituted: &Matrix| {
        keep_solved_value(rank, &values, parameter_ex, value_ex, substituted)
    };
    values_or_condition(
        "solve",
        m,
        rank,
        &input.parameters,
        settings,
        &candidates,
        keep,
    )
}

/// The coefficient matrix of a system, its columns in [`SystemInput::reversed_var_exs`] order:
/// the order `linsolve` solves in, so the pivot columns are those of the unknowns the printed
/// answer solves for. An equation that is no polynomial in an unknown is an error.
fn coefficient_matrix(input: &SystemInput) -> Result<Matrix, EngineError> {
    let unknowns = input.reversed_var_exs();
    let rows = input
        .equations
        .iter()
        .map(|equation| coefficients(equation, &unknowns))
        .collect::<Result<Vec<_>, _>>()?;
    Matrix::new(rows).map_err(math)
}

/// The coefficient of each of `unknowns` in `equation`, in their order.
fn coefficients(equation: &Ex, unknowns: &[Ex]) -> Result<Vec<Ex>, EngineError> {
    unknowns
        .iter()
        .map(|unknown| {
            equation.coeff(unknown, 1).ok_or_else(|| {
                EngineError::Internal(
                    "solve: a linear equation is polynomial in its unknowns".to_owned(),
                )
            })
        })
        .collect()
}

/// The values of the printed results as symplex expressions in `ctx`: the right side of every
/// relation, relations inside a vector result included. A result of any other shape is an
/// internal error — the operation answers solution entries only.
fn result_values(ctx: &Context, results: &[Expr]) -> Result<Vec<Ex>, EngineError> {
    fn collect(ctx: &Context, expr: &Expr, values: &mut Vec<Ex>) -> Result<(), EngineError> {
        match expr {
            Expr::Node(Head::Eq, sides) if sides.len() == 2 => {
                values.push(to_ex(ctx, &sides[1])?);
                Ok(())
            }
            Expr::Node(Head::Vector, items) => {
                for item in items {
                    collect(ctx, item, values)?;
                }
                Ok(())
            }
            _ => Err(EngineError::Internal(
                "solve: a result is no solution entry".to_owned(),
            )),
        }
    }
    let mut values = Vec::new();
    for result in results {
        collect(ctx, result, &mut values)?;
    }
    Ok(values)
}

/// Whether `ex` holds one of the parameters: a free symbol of theirs, so a constant like `pi`
/// or `2` does not count.
fn holds_parameter(ex: &Ex, parameters: &[String]) -> bool {
    holds_symbol(ex, |name| {
        parameters.iter().any(|parameter| parameter == name)
    })
}

/// `ex` with every factor removed that no parameter value can make vanish: a factor holding no
/// parameter (a constant like `pi` or `2` never vanishes), and one the request's declarations
/// keep from zero — `is_zero() == Some(false)` in the system's context, which carries them.
/// What remains is the part of `ex` a special value can still zero.
fn drop_fixed_factors(ex: &Ex, parameters: &[String]) -> Ex {
    // The constant in front of the factors never vanishes and only clutters the condition.
    let (_, factors) = ex.factor_list_all();
    let mut kept = ex.context().int(1);
    for (factor, multiplicity) in factors {
        if !holds_parameter(&factor, parameters) || factor.is_zero() == Some(false) {
            continue;
        }
        kept = &kept * &factor.powi(i64::from(multiplicity));
    }
    kept
}

/// The minor with every factor it shares with a denominator removed, repeatedly so
/// multiplicities go: a value already visible in a printed result's denominator is not warned
/// about. Each denominator reads through [`drop_fixed_factors`] first — a factor no value can
/// make vanish shows nothing. A gcd that is no polynomial gives no removal.
fn remove_shared_factors(minor: &Ex, denominators: &[Ex], parameters: &[String]) -> Ex {
    let mut reduced = minor.clone();
    for denominator in denominators {
        let denominator = drop_fixed_factors(denominator, parameters);
        loop {
            let Some(common) = reduced.gcd_all(&denominator) else {
                break;
            };
            if !holds_parameter(&common, parameters) {
                break;
            }
            // The gcd reads sign-normalised, so the quotient can come out negated — the roots
            // are the same. ratsimp cancels the factor; simplify alone distributes the quotient
            // over a sum instead.
            let divided = (&reduced / &common).ratsimp();
            if divided == reduced {
                break;
            }
            reduced = divided;
        }
    }
    reduced
}

/// Whether the value stays for a solved system: the coefficient matrix loses rank there — the
/// minor check says AllZero or Undecided, never a guess either way — and every printed result
/// is still defined, so the answer hides the value. A result undefined there already shows it;
/// a value is named only when every result is certainly defined.
fn keep_solved_value(
    rank: usize,
    values: &[Ex],
    parameter_ex: &Ex,
    value_ex: &Ex,
    substituted: &Matrix,
) -> Result<bool, EngineError> {
    match minors_check(substituted, rank)? {
        Minors::AnyNonzero => return Ok(false),
        Minors::AllZero | Minors::Undecided => {}
    }
    Ok(all_defined(values, parameter_ex, value_ex))
}

/// The augmented matrix `[A|b]` of the system: one row per equation — the coefficients of
/// the unknowns and the negated constant part, so an equation `Σ Aⱼ·xⱼ + c = 0` is the row
/// `[A₁ … Aₙ | −c]`. The system is linear in the unknowns (both analyses gate on a `linsolve`
/// answer, which refuses a nonlinear system), so each coefficient is the equation's coefficient
/// of the unknown and the constant part is the equation with every unknown substituted by zero.
fn augmented_matrix(input: &SystemInput) -> Result<Matrix, EngineError> {
    let zero = input.ctx.int(0);
    // Every unknown at zero at once, one pass per equation.
    let at_zero: Vec<(&Ex, &Ex)> = input
        .var_exs
        .iter()
        .map(|unknown| (unknown, &zero))
        .collect();
    let mut rows = Vec::with_capacity(input.equations.len());
    for equation in &input.equations {
        let mut row = coefficients(equation, &input.var_exs)?;
        row.push(-equation.subs_map(&at_zero));
        rows.push(row);
    }
    Matrix::new(rows).map_err(math)
}

/// The outcome of collecting the candidate values of a one-parameter analysis.
/// Solve each candidate for the one parameter and collect the values, with the filtering every
/// one-parameter analysis shares: non-real values dropped when the parameter is real for the
/// session and duplicates dropped. `None` — a candidate cannot be solved completely, or a value
/// is in radicals — switches the whole warning to the condition form.
fn collect_values(
    parameter: &str,
    settings: &EvalSettings,
    candidates: &[Candidate],
) -> Option<Vec<Expr>> {
    let mut values: Vec<Expr> = Vec::new();
    for candidate in candidates {
        match solve_candidate(&candidate.equation, parameter, settings) {
            SolveOutcome::Values(found) => values.extend(found),
            SolveOutcome::Unsolved => return None,
        }
    }
    // Non-real values are dropped when the parameter is real for the session.
    if !complex_for(settings, parameter) {
        let fresh = new_context();
        values.retain(|value| match to_ex(&fresh, value) {
            Ok(ex) => ex.is_real() != Some(false),
            Err(_) => true,
        });
    }
    dedup(&mut values);
    // Checking a value in radicals costs far more than the answer, and it reads worse than
    // the condition it solves.
    if values.iter().any(holds_radical) {
        return None;
    }
    Some(values)
}

/// The one-parameter path: solve each candidate and keep the values whose check proves the
/// answer changes (or cannot prove it does not). Any candidate that cannot be solved
/// completely — an error, the periodic warning, a result that is no `parameter = value` —
/// switches the whole warning to the condition form. `keep` decides whether a value stays,
/// reading the parameter and value symbols and the matrix substituted at the value, already
/// checked for undefined entries.
fn one_parameter(
    call: &str,
    m: &Matrix,
    rank: usize,
    parameter: &str,
    settings: &EvalSettings,
    candidates: &[Candidate],
    keep: impl Fn(&Ex, &Ex, &Matrix) -> Result<bool, EngineError>,
) -> Result<Option<Kind>, EngineError> {
    let ctx = m.context();
    let Some(values) = collect_values(parameter, settings, candidates) else {
        return matrix_condition_form(call, m, rank, candidates);
    };
    let parameter_ex = ctx.symbol(parameter);
    // A value where the matrix itself is undefined says nothing about the answer.
    kept_values(&ctx, values, |value_ex| {
        let substituted = m.subs(&parameter_ex, value_ex);
        Ok(matrix_undefined(&substituted) != Some(true)
            && keep(&parameter_ex, value_ex, &substituted)?)
    })
}

/// The values `keep` accepts, in order, as the warning names them; `None` when it accepts none.
/// A value that cannot be read back stays, since an undecided check keeps.
fn kept_values(
    ctx: &Context,
    values: Vec<Expr>,
    keep: impl Fn(&Ex) -> Result<bool, EngineError>,
) -> Result<Option<Kind>, EngineError> {
    let mut kept: Vec<Expr> = Vec::new();
    for value in values {
        let stays = match to_ex(ctx, &value) {
            Ok(value_ex) => keep(&value_ex)?,
            Err(_) => true,
        };
        if stays {
            kept.push(value);
        }
    }
    if kept.is_empty() {
        return Ok(None);
    }
    kept.sort_by(compare_values);
    Ok(Some(Kind::Values(kept)))
}

/// The condition form: name what must vanish, one condition per candidate. Empty candidates
/// give no warning.
fn condition_form(candidates: &[Candidate]) -> Option<Kind> {
    if candidates.is_empty() {
        return None;
    }
    Some(Kind::Condition(
        candidates
            .iter()
            .map(|candidate| candidate.condition.clone())
            .collect(),
    ))
}

/// The condition form of the matrix calls (see [`condition_form`]). For `rank`, no warning at
/// all when some `r`×`r` minor never vanishes — the rank then never drops, whatever the
/// parameters do.
fn matrix_condition_form(
    call: &str,
    m: &Matrix,
    rank: usize,
    candidates: &[Candidate],
) -> Result<Option<Kind>, EngineError> {
    if !candidates.is_empty() && call == "rank" && some_minor_never_vanishes(m, rank)? {
        return Ok(None);
    }
    Ok(condition_form(candidates))
}

/// The outcome of solving one candidate equation for the parameter.
enum SolveOutcome {
    /// `parameter = value` results (empty when solved completely with no solution).
    Values(Vec<Expr>),
    /// Not solved completely: an error, the periodic warning, or a result that is no value.
    Unsolved,
}

/// Solve `equation = 0` for `parameter` through [`crate::ops::solve`], so the request's
/// declarations of the parameter apply. Solve's own warnings are not passed on; only the
/// periodic-equation warning marks the candidate unsolved, as does any result that is not a
/// plain `parameter = value` (an echoed equation, an arbitrary constant).
fn solve_candidate(equation: &Expr, parameter: &str, settings: &EvalSettings) -> SolveOutcome {
    let relation = eq(equation.clone(), int(0));
    let vars = [Name::new(parameter)];
    let Ok(output) = solve_run(&relation, &relation, &vars, settings) else {
        return SolveOutcome::Unsolved;
    };
    if output
        .warning
        .as_deref()
        .is_some_and(|warning| warning.contains(PERIODIC_WARNING))
    {
        return SolveOutcome::Unsolved;
    }
    if output.results.is_empty() {
        return SolveOutcome::Values(Vec::new());
    }
    let mut values = Vec::new();
    for result in &output.results {
        let Expr::Node(Head::Eq, sides) = result else {
            return SolveOutcome::Unsolved;
        };
        let [left, right] = sides.as_slice() else {
            return SolveOutcome::Unsolved;
        };
        let Expr::Sym(name) = left else {
            return SolveOutcome::Unsolved;
        };
        if name.as_str() != parameter || holds_solution_constant(right) {
            return SolveOutcome::Unsolved;
        }
        values.push(right.clone());
    }
    SolveOutcome::Values(values)
}

/// Whether `expr` holds an arbitrary constant (`@1`) or an integer parameter (`@n1`) — a
/// solution family, not a value to check.
fn holds_solution_constant(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Sym(name) if acas_expr::lexer::is_arbitrary_constant(name.as_str())
            || acas_expr::names::is_integer_parameter(name.as_str()))
    })
}

/// Whether every one of `entries` is certainly defined at the value.
fn all_defined(entries: &[Ex], parameter_ex: &Ex, value_ex: &Ex) -> bool {
    entries
        .iter()
        .all(|entry| undefined(&entry.subs(parameter_ex, value_ex)) == Some(false))
}

/// Whether the value stays for `rank`, `row_reduce` and `nullspace`: the rank drops at the
/// value, or the generic result is undefined there. A value is dropped only on an exact
/// no-change; an undecided check keeps it. `substituted` is the matrix at the value, already
/// checked for undefined entries.
fn keep_value(
    rank: usize,
    entries: &[Ex],
    parameter_ex: &Ex,
    value_ex: &Ex,
    substituted: &Matrix,
) -> Result<bool, EngineError> {
    match minors_check(substituted, rank)? {
        // The rank drops.
        Minors::AllZero => return Ok(true),
        Minors::Undecided => return Ok(true),
        Minors::AnyNonzero => {}
    }
    // The rank holds: the answer changes only where the generic result is undefined there.
    Ok(!all_defined(entries, parameter_ex, value_ex))
}

/// Whether the eigenvectors value stays: the generic result substituted at the value is
/// undefined, its stacked vectors lose rank, or their number differs from `eigenvects` of the
/// substituted matrix. Counting alone is not enough — the vectors can collapse into one.
/// `substituted` is the matrix at the value, already checked for undefined entries.
fn keep_eigen_value(
    groups: &[(Ex, usize, Vec<Matrix>)],
    parameter_ex: &Ex,
    value_ex: &Ex,
    substituted: &Matrix,
) -> Result<bool, EngineError> {
    let mut vectors: Vec<Vec<Ex>> = Vec::new();
    for (eigenvalue, _, basis) in groups {
        if undefined(&eigenvalue.subs(parameter_ex, value_ex)) != Some(false) {
            return Ok(true);
        }
        for vector in basis {
            let mut row = Vec::new();
            for entry in vector.iter() {
                let at = entry.subs(parameter_ex, value_ex).simplify();
                if undefined(&at) != Some(false) {
                    return Ok(true);
                }
                row.push(at);
            }
            vectors.push(row);
        }
    }
    let count = vectors.len();
    if count > 0 {
        let stacked = Matrix::new(vectors).map_err(math)?;
        match minors_check(&stacked, count)? {
            Minors::AnyNonzero => {}
            Minors::AllZero | Minors::Undecided => return Ok(true),
        }
    }
    match substituted.eigenvects() {
        Ok(at_value) => {
            let found: usize = at_value.iter().map(|(_, _, basis)| basis.len()).sum();
            Ok(found != count)
        }
        Err(_) => Ok(true),
    }
}

/// Whether the value stays for `solve`: the system substituted at the value is solvable —
/// `linsolve` answers a solution, or errors, and an undecided check keeps the value; only an
/// Inconsistent answer drops it. Unlike [`keep_value`], this tests whether the system is
/// solvable, not whether a rank changes.
fn keep_solve_value(equations: &[Ex], vars: &[Ex], parameter_ex: &Ex, value_ex: &Ex) -> bool {
    let at_value: Vec<Ex> = equations
        .iter()
        .map(|equation| equation.subs(parameter_ex, value_ex))
        .collect();
    !matches!(linsolve(&at_value, vars), Ok(LinearSolution::Inconsistent))
}

/// The three-valued minor check on a matrix at rank `r`: `AllZero` when every `r`×`r` minor is
/// certainly zero (the rank is below `r`), `AnyNonzero` at the first certainly nonzero one, and
/// `Undecided` when any minor cannot be decided — never a guess either way.
enum Minors {
    AllZero,
    AnyNonzero,
    Undecided,
}

/// The minor check on `m` at rank `r` (see [`Minors`]).
fn minors_check(m: &Matrix, r: usize) -> Result<Minors, EngineError> {
    let Some((row_sets, col_sets)) = minor_sets(m, r, MAX_MINORS) else {
        return Ok(Minors::Undecided);
    };
    let mut undecided = false;
    for rows in &row_sets {
        for cols in &col_sets {
            let simplified = minor_at(m, rows, cols)?.simplify();
            match undefined(&simplified) {
                Some(false) => {}
                _ => {
                    undecided = true;
                    continue;
                }
            }
            match simplified.is_zero() {
                Some(true) => {}
                Some(false) => return Ok(Minors::AnyNonzero),
                None => undecided = true,
            }
        }
    }
    Ok(if undecided {
        Minors::Undecided
    } else {
        Minors::AllZero
    })
}

/// Whether some `r`×`r` minor of `m` never vanishes: its numerator is a nonzero constant, so
/// the rank is `r` for every parameter value. Only small matrices are enumerated; a larger one
/// answers `false` (no suppression) rather than running unbounded.
fn some_minor_never_vanishes(m: &Matrix, r: usize) -> Result<bool, EngineError> {
    let Some((row_sets, col_sets)) = minor_sets(m, r, MAX_SYMBOLIC_MINORS) else {
        return Ok(false);
    };
    for rows in &row_sets {
        for cols in &col_sets {
            let minor = minor_at(m, rows, cols)?;
            let (numerator, _) = minor.simplify().as_numer_denom();
            if numerator.free_symbols().is_empty() && numerator.is_zero() == Some(false) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The row and column index sets enumerating the `r`×`r` minors of a matrix.
type MinorSets = (Vec<Vec<usize>>, Vec<Vec<usize>>);

/// The row and column sets of the `r`×`r` minors of `m`, or `None` when `r` is out of range or
/// there are more than `cap` of them.
fn minor_sets(m: &Matrix, r: usize, cap: usize) -> Option<MinorSets> {
    let (nrows, ncols) = m.shape();
    if r == 0 || r > nrows || r > ncols {
        return None;
    }
    let row_sets = combinations(nrows, r);
    let col_sets = combinations(ncols, r);
    if row_sets.len() * col_sets.len() > cap {
        return None;
    }
    Some((row_sets, col_sets))
}

/// The minor of `m` at the given rows and columns.
fn minor_at(m: &Matrix, rows: &[usize], cols: &[usize]) -> Result<Ex, EngineError> {
    m.extract(rows, cols).map_err(math)?.det().map_err(math)
}

/// The `r`×`r` minor of `m` at its independent rows and the given columns, simplified.
fn pivot_minor_at(m: &Matrix, cols: &[usize]) -> Result<Ex, EngineError> {
    let (_, rows) = m.transpose().rref();
    Ok(minor_at(m, &rows, cols)?.simplify())
}

/// Push the candidate of the pivot minor of `m` at its independent rows and the given columns.
fn push_pivot_minor(
    candidates: &mut Vec<Candidate>,
    m: &Matrix,
    cols: &[usize],
) -> Result<(), EngineError> {
    push_candidate(candidates, &pivot_minor_at(m, cols)?)
}

/// Push the candidate of `ex` (an expression that must vanish) onto `candidates`, deduplicated
/// up to sign. A numerator that is a nonzero constant never vanishes, so it gives
/// no candidate; one that is identically zero proves nothing and bails out (the caller falls
/// back to the general wording).
fn push_candidate(candidates: &mut Vec<Candidate>, ex: &Ex) -> Result<(), EngineError> {
    let simplified = ex.simplify();
    let (numerator, _) = simplified.as_numer_denom();
    match numerator.is_zero() {
        Some(true) => {
            return Err(EngineError::Internal(
                "a candidate that is identically zero".to_owned(),
            ));
        }
        Some(false) if numerator.free_symbols().is_empty() => return Ok(()),
        _ => {}
    }
    let candidate = Candidate {
        equation: present(from_ex(&simplified)?),
        condition: unsigned(present(from_ex(&readable_condition(&numerator))?)),
        numerator,
    };
    let same = |seen: &Candidate| {
        (&seen.numerator - &candidate.numerator)
            .simplify()
            .is_zero()
            == Some(true)
            || (&seen.numerator + &candidate.numerator)
                .simplify()
                .is_zero()
                == Some(true)
    };
    if !candidates.iter().any(same) {
        candidates.push(candidate);
    }
    Ok(())
}

/// `ex` as a condition reads it, vanishing exactly where `ex` does: a product of its distinct
/// factors that hold a symbol, free of constants and repeated factors, so that each factor
/// reads as a separate case. An `ex` that is no product or power is only expanded, which
/// keeps the order of its terms.
pub(crate) fn readable_condition(ex: &Ex) -> Ex {
    let (_, factors) = ex.factor_list_all();
    let factors: Vec<_> = factors
        .into_iter()
        .filter(|(factor, _)| !factor.free_symbols().is_empty())
        .collect();
    match factors.as_slice() {
        [] => ex.expand(),
        [(_, 1)] if ex.expr_type() != ExprType::Mul => ex.expand(),
        _ => factors
            .into_iter()
            .map(|(factor, _)| factor)
            .reduce(|product, factor| &product * &factor)
            .unwrap_or_else(|| ex.clone()),
    }
}

/// Push the candidate of a denominator of `entry`'s value: the result is undefined where the
/// denominator vanishes. A denominator of one gives no candidate ([`push_candidate`] skips a
/// nonzero constant numerator).
fn push_denominator(candidates: &mut Vec<Candidate>, entry: &Ex) -> Result<(), EngineError> {
    let (_, denominator) = entry.simplify().as_numer_denom();
    push_candidate(candidates, &denominator)
}

/// Push the denominator candidates of every entry.
fn push_denominators<'a>(
    candidates: &mut Vec<Candidate>,
    entries: impl IntoIterator<Item = &'a Ex>,
) -> Result<(), EngineError> {
    for entry in entries {
        push_denominator(candidates, entry)?;
    }
    Ok(())
}

/// `condition` without a leading minus, which says nothing about where it vanishes.
pub(crate) fn unsigned(condition: Expr) -> Expr {
    match condition {
        Expr::Node(Head::Neg, mut inner) if inner.len() == 1 => inner.remove(0),
        other => other,
    }
}

/// Whether `ex` is undefined (`zoo` or `nan`): `Some(true)` certainly, `Some(false)` certainly
/// not, `None` when the value cannot be read back.
fn undefined(ex: &Ex) -> Option<bool> {
    match from_ex(&ex.simplify()) {
        Ok(expr) => Some(expr.any(|node| {
            matches!(node, Expr::Sym(name) if name.as_str() == "zoo" || name.as_str() == "nan")
        })),
        Err(_) => None,
    }
}

/// Whether any entry of `m` is undefined (see [`undefined`]).
fn matrix_undefined(m: &Matrix) -> Option<bool> {
    let mut undecided = false;
    for entry in m.iter() {
        match undefined(entry) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => undecided = true,
        }
    }
    if undecided { None } else { Some(false) }
}

/// Whether `expr` holds a radical or a `RootOf`, where substituting and simplifying is
/// expensive.
fn holds_radical(expr: &Expr) -> bool {
    expr.any(|node| match node {
        Expr::Node(head, _) if head.is_root_of() => true,
        Expr::Node(Head::Fn(name), _) if name.as_str() == "sqrt" => true,
        Expr::Node(Head::Pow, args) => matches!(args.as_slice(), [_, exponent]
            if numeric_value(exponent).is_some_and(|value| !value.is_integer())),
        _ => false,
    })
}

/// All `r`-element subsets of `0..n`, in lexicographic order.
fn combinations(n: usize, r: usize) -> Vec<Vec<usize>> {
    let mut sets = Vec::new();
    let mut current = Vec::with_capacity(r);
    combine(n, r, 0, &mut current, &mut sets);
    sets
}

/// The worker of [`combinations`].
fn combine(n: usize, r: usize, start: usize, current: &mut Vec<usize>, sets: &mut Vec<Vec<usize>>) {
    if current.len() == r {
        sets.push(current.clone());
        return;
    }
    for i in start..n {
        current.push(i);
        combine(n, r, i + 1, current, sets);
        current.pop();
    }
}

/// Drop duplicate expressions, keeping the first of each.
fn dedup(exprs: &mut Vec<Expr>) {
    let mut seen = std::collections::HashSet::new();
    exprs.retain(|expr| seen.insert(expr.clone()));
}

/// The order of two values: numbers numerically first, then by printed text.
fn compare_values(a: &Expr, b: &Expr) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (numeric_value(a), numeric_value(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => acas_expr::print_canonical(a).cmp(&acas_expr::print_canonical(b)),
    }
}
