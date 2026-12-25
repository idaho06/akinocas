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

use acas_engine::{EngineError, EvalSettings};
use acas_expr::ast::BinderRole;
use acas_expr::build::{eq, int};
use acas_expr::{Expr, Head, Name, free_variable_names};
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::matrix::Matrix;

use crate::context::{from_ex, math, new_context, to_ex};
use crate::from_tree::ROOT_OF;
use crate::ops::declared::complex_for;
use crate::ops::evaluate_operands;
use crate::ops::matrix::{is_matrix, matrix_arg};
use crate::ops::simplify::numeric_value;
use crate::ops::solve::{GENERIC_CALLS, PERIODIC_WARNING, run as solve_run};
use crate::present::present;

/// The largest matrix the analysis reads in either direction; above it the work is not bounded
/// well enough, so the warning falls back to the general wording.
const MAX_SIZE: usize = 6;

/// The largest square matrix whose eigenvectors are analyzed: the eigenvalue work grows much
/// faster than the elimination the other calls need.
const MAX_EIGEN_SIZE: usize = 4;

/// The most `r`×`r` minors enumerated on a symbolic matrix (the check that some minor never
/// vanishes); above it the check is skipped rather than run unbounded.
const MAX_SYMBOLIC_MINORS: usize = 40;

/// The most minors enumerated on a substituted (constant) matrix; within [`MAX_SIZE`] the most
/// there can be is `C(6,3)² = 400`.
const MAX_MINORS: usize = 500;

/// One call's warning, as structured data: the engine formats it, converting values and
/// conditions back to the session's angle unit first.
pub(crate) struct CallWarning {
    /// The call's name (`rank`, `nullspace`, `row_reduce`, `eigenvectors`).
    pub(crate) call: String,
    /// The parameters of the call's argument, in name order.
    pub(crate) parameters: Vec<String>,
    /// What the warning names.
    pub(crate) kind: Kind,
}

/// What a warning names: the values to check, the condition it can differ only under, or
/// neither (the general wording).
pub(crate) enum Kind {
    /// `(parameter, value)` pairs: `check a = 1 separately`.
    Values(Vec<(String, Expr)>),
    /// One condition per candidate: `it can differ only where … = 0`.
    Condition(Vec<Expr>),
    /// `special values can differ`.
    General,
}

/// The outcome of analyzing one call.
enum Analysis {
    /// No warning: no value changes the answer, or the call is not readable as a matrix.
    None,
    /// A warning of the given kind.
    Warning(Kind),
    /// The general wording: nothing better can be said.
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

/// The shared state of one call's analysis.
struct CallState<'a> {
    /// The call's name.
    call: &'a str,
    /// The context the matrix lives in.
    ctx: &'a Context,
    /// The matrix.
    m: &'a Matrix,
    /// The generic rank.
    rank: usize,
    /// The parameters, in name order.
    parameters: &'a [String],
    /// The settings the operation runs with.
    settings: &'a EvalSettings,
}

/// The generic result of the call, for the denominator candidates and the value checks.
enum GenericResult<'a> {
    /// `rank`: the answer is a number, never undefined at a value.
    Number,
    /// `row_reduce` and `nullspace`: the entries of the generic result.
    Entries(Vec<&'a Ex>),
    /// `eigenvectors`: the (eigenvalue, multiplicity, basis) groups.
    Eigen(&'a [(Ex, usize, Vec<Matrix>)]),
}

/// The warnings for every call of [`GENERIC_CALLS`] in `asked` whose argument holds a variable.
/// `asked` is the expression as asked, before the operand passes replace the calls by their
/// values; each call's argument is evaluated here instead. A call whose argument mentions a
/// variable bound around it is left alone — its matrix changes with every value the binder
/// runs through, so there is no one general answer to warn about — and so is a call whose
/// argument holds no variable at all.
pub(crate) fn warnings(asked: &Expr, settings: &EvalSettings) -> Vec<CallWarning> {
    let mut found = Vec::new();
    collect_calls(asked, &mut Vec::new(), &mut found);
    let mut warnings = Vec::new();
    for (call, arg, bound) in found {
        // A variable bound around the call occurs in the argument: no single general answer.
        if arg.any(|node| matches!(node, Expr::Sym(name) if bound.contains(&name))) {
            continue;
        }
        let parameters: Vec<String> = free_variable_names(arg)
            .iter()
            .map(|name| name.as_str().to_owned())
            .collect();
        if parameters.is_empty() {
            continue;
        }
        match analyze(call, arg, &parameters, settings) {
            Analysis::None => {}
            Analysis::Warning(kind) => warnings.push(CallWarning {
                call: call.to_owned(),
                parameters,
                kind,
            }),
            Analysis::General => warnings.push(CallWarning {
                call: call.to_owned(),
                parameters,
                kind: Kind::General,
            }),
        }
    }
    warnings
}

/// Every call of [`GENERIC_CALLS`] in `expr`, pre-order, with its argument and the variables
/// bound around it — the walk mirrors [`free_variable_names`], so a binder's body is walked
/// with its variable bound and a declaration's domain words are never walked.
fn collect_calls<'a>(
    expr: &'a Expr,
    bound: &mut Vec<&'a Name>,
    found: &mut Vec<(&'a str, &'a Expr, Vec<&'a Name>)>,
) {
    let Expr::Node(head, children) = expr else {
        return;
    };
    if *head == Head::Declare {
        if let Some(first) = children.first() {
            collect_calls(first, bound, found);
        }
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
                collect_calls(child, bound, found);
                bound.truncate(depth);
            }
            Some(BinderRole::Outside) | None => collect_calls(child, bound, found),
        }
    }
}

/// The analysis of one call: evaluate the argument, read it as a matrix, and work out the
/// warning. An argument that does not evaluate to a readable matrix keeps the call as typed, so
/// there is no warning; any error after that falls back to the general wording.
fn analyze(call: &str, arg: &Expr, parameters: &[String], settings: &EvalSettings) -> Analysis {
    let evaluated = match evaluate_operands(arg, settings, None) {
        Ok(evaluated) => evaluated,
        Err(_) => return Analysis::General,
    };
    if !is_matrix(&evaluated) {
        return Analysis::None;
    }
    let (ctx, m, is_vector) = match matrix_arg(&evaluated, settings) {
        Ok(parts) => parts,
        Err(_) => return Analysis::None,
    };
    let (nrows, ncols) = m.shape();
    if nrows > MAX_SIZE || ncols > MAX_SIZE {
        return Analysis::General;
    }
    if call == "eigenvectors" {
        // A vector or a rectangular matrix is a math error for the call itself.
        if is_vector || nrows != ncols {
            return Analysis::None;
        }
        if nrows > MAX_EIGEN_SIZE {
            return Analysis::General;
        }
    }
    match analyze_matrix(call, &ctx, &m, parameters, settings) {
        Ok(analysis) => analysis,
        Err(_) => Analysis::General,
    }
}

/// The analysis of one call on its matrix: the candidates, then the values or the condition.
fn analyze_matrix(
    call: &str,
    ctx: &Context,
    m: &Matrix,
    parameters: &[String],
    settings: &EvalSettings,
) -> Result<Analysis, EngineError> {
    let (rref, pivots) = m.rref();
    let rank = pivots.len();
    if rank == 0 {
        // The zero matrix has nowhere to drop.
        return Ok(Analysis::None);
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    // The minor at the independent rows and columns: the rank can only drop where it vanishes.
    // The eigenvectors do not depend on the rank of `M` itself, only on that of each `M - λ*I`.
    if call != "eigenvectors" {
        let (_, row_pivots) = m.transpose().rref();
        push_candidate(&mut candidates, &pivot_minor(m, &row_pivots, &pivots)?)?;
    }
    // The generic result, for the denominator candidates and the value checks.
    let nullspace = (call == "nullspace").then(|| m.nullspace());
    let eigen = if call == "eigenvectors" {
        let groups = m.eigenvects().map_err(math)?;
        // Eigenvalues in radicals or RootOf make the checking expensive: no values then.
        for (value, _, _) in &groups {
            if holds_expensive_eigenvalue(&from_ex(value)?) {
                return Ok(Analysis::General);
            }
        }
        Some(groups)
    } else {
        None
    };
    let generic = match call {
        "row_reduce" => {
            for entry in rref.iter() {
                push_denominator(&mut candidates, ctx, entry)?;
            }
            GenericResult::Entries(rref.iter().collect())
        }
        "nullspace" => {
            let basis = nullspace.as_deref().unwrap_or(&[]);
            for vector in basis {
                for entry in vector.iter() {
                    push_denominator(&mut candidates, ctx, entry)?;
                }
            }
            GenericResult::Entries(basis.iter().flat_map(|vector| vector.iter()).collect())
        }
        "eigenvectors" => {
            let Some(groups) = eigen.as_deref() else {
                return Err(EngineError::Internal(
                    "eigenvectors without its groups".to_owned(),
                ));
            };
            for (value, _, basis) in groups {
                push_denominator(&mut candidates, ctx, value)?;
                for vector in basis {
                    for entry in vector.iter() {
                        push_denominator(&mut candidates, ctx, entry)?;
                    }
                }
            }
            // Two eigenvalues become equal.
            for i in 0..groups.len() {
                for j in i + 1..groups.len() {
                    let difference = (&groups[i].0 - &groups[j].0).simplify();
                    push_candidate(&mut candidates, &difference)?;
                }
            }
            // The minor of each M - λ*I: the eigenspace can only grow where it vanishes.
            let eye = Matrix::identity(ctx, m.shape().0).map_err(math)?;
            for (value, _, _) in groups {
                let shifted = m.sub(&eye.scale(value)).map_err(math)?;
                let (_, shifted_pivots) = shifted.rref();
                if shifted_pivots.is_empty() {
                    continue;
                }
                let (_, shifted_rows) = shifted.transpose().rref();
                let minor = pivot_minor(&shifted, &shifted_rows, &shifted_pivots)?;
                push_candidate(&mut candidates, &minor)?;
            }
            GenericResult::Eigen(groups)
        }
        _ => GenericResult::Number,
    };
    let state = CallState {
        call,
        ctx,
        m,
        rank,
        parameters,
        settings,
    };
    if parameters.len() == 1 {
        one_parameter(&state, &generic, &candidates)
    } else {
        condition_form(&state, &candidates)
    }
}

/// The one-parameter path: solve each candidate and keep the values whose check proves the
/// answer changes (or cannot prove it does not). Any candidate that cannot be solved
/// completely — an error, the periodic warning, a result that is no `parameter = value` —
/// switches the whole warning to the condition form.
fn one_parameter(
    state: &CallState,
    generic: &GenericResult,
    candidates: &[Candidate],
) -> Result<Analysis, EngineError> {
    let parameter = &state.parameters[0];
    let mut values: Vec<Expr> = Vec::new();
    for candidate in candidates {
        match solve_candidate(&candidate.equation, parameter, state.settings) {
            SolveOutcome::Values(found) => values.extend(found),
            SolveOutcome::NoValues => {}
            SolveOutcome::Unsolved => return condition_form(state, candidates),
        }
    }
    // Non-real values are dropped when the parameter is real for the session.
    if !complex_for(state.settings, parameter) {
        values.retain(|value| match to_ex(&new_context(), value) {
            Ok(ex) => ex.is_real() != Some(false),
            Err(_) => true,
        });
    }
    dedup(&mut values);
    let mut kept: Vec<(String, Expr)> = Vec::new();
    for value in values {
        let stays = match generic {
            GenericResult::Eigen(groups) => keep_eigen_value(state, groups, parameter, &value)?,
            _ => keep_value(state, generic, parameter, &value)?,
        };
        if stays {
            kept.push((parameter.clone(), value));
        }
    }
    if kept.is_empty() {
        return Ok(Analysis::None);
    }
    kept.sort_by(|a, b| compare_values(&a.1, &b.1));
    Ok(Analysis::Warning(Kind::Values(kept)))
}

/// The condition form: name what must vanish. For `rank`, no warning at all when some `r`×`r`
/// minor never vanishes — the rank then never drops, whatever the parameters do.
fn condition_form(state: &CallState, candidates: &[Candidate]) -> Result<Analysis, EngineError> {
    if candidates.is_empty() {
        return Ok(Analysis::None);
    }
    if state.call == "rank" && some_minor_never_vanishes(state.m, state.rank)? {
        return Ok(Analysis::None);
    }
    Ok(Analysis::Warning(Kind::Condition(
        candidates
            .iter()
            .map(|candidate| candidate.condition.clone())
            .collect(),
    )))
}

/// The outcome of solving one candidate equation for the parameter.
enum SolveOutcome {
    /// `parameter = value` results.
    Values(Vec<Expr>),
    /// Solved completely, with no solution.
    NoValues,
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
        return SolveOutcome::NoValues;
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

/// Whether the value stays for `rank`, `row_reduce` and `nullspace`: the rank drops at the
/// value, or the generic result is undefined there. A value is dropped only on an exact
/// no-change; an undecided check keeps it.
fn keep_value(
    state: &CallState,
    generic: &GenericResult,
    parameter: &str,
    value: &Expr,
) -> Result<bool, EngineError> {
    let Ok(value_ex) = to_ex(state.ctx, value) else {
        return Ok(true);
    };
    let parameter_ex = state.ctx.symbol(parameter);
    let substituted = state.m.subs(&parameter_ex, &value_ex);
    // A value where the matrix itself is undefined says nothing about the answer.
    if matrix_undefined(&substituted) == Some(true) {
        return Ok(false);
    }
    match minors_check(&substituted, state.rank)? {
        // The rank drops.
        Minors::AllZero => return Ok(true),
        Minors::Undecided => return Ok(true),
        Minors::AnyNonzero => {}
    }
    // The rank holds: the answer changes only where the generic result is undefined there.
    let GenericResult::Entries(entries) = generic else {
        return Ok(false);
    };
    for entry in entries {
        if undefined(&entry.subs(&parameter_ex, &value_ex)) != Some(false) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the eigenvectors value stays: the generic result substituted at the value is
/// undefined, its stacked vectors lose rank, or their number differs from `eigenvects` of the
/// substituted matrix. Counting alone is not enough — the vectors can collapse into one.
fn keep_eigen_value(
    state: &CallState,
    groups: &[(Ex, usize, Vec<Matrix>)],
    parameter: &str,
    value: &Expr,
) -> Result<bool, EngineError> {
    let Ok(value_ex) = to_ex(state.ctx, value) else {
        return Ok(true);
    };
    let parameter_ex = state.ctx.symbol(parameter);
    let substituted = state.m.subs(&parameter_ex, &value_ex);
    if matrix_undefined(&substituted) == Some(true) {
        return Ok(false);
    }
    let mut vectors: Vec<Vec<Ex>> = Vec::new();
    for (eigenvalue, _, basis) in groups {
        if undefined(&eigenvalue.subs(&parameter_ex, &value_ex)) != Some(false) {
            return Ok(true);
        }
        for vector in basis {
            let mut row = Vec::new();
            for entry in vector.iter() {
                let at = entry.subs(&parameter_ex, &value_ex);
                if undefined(&at) != Some(false) {
                    return Ok(true);
                }
                row.push(at.simplify());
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
    let (nrows, ncols) = m.shape();
    if r == 0 || r > nrows || r > ncols {
        return Ok(Minors::Undecided);
    }
    let row_sets = combinations(nrows, r);
    let col_sets = combinations(ncols, r);
    if row_sets.len() * col_sets.len() > MAX_MINORS {
        return Ok(Minors::Undecided);
    }
    let mut undecided = false;
    for rows in &row_sets {
        for cols in &col_sets {
            let minor = m.extract(rows, cols).map_err(math)?.det().map_err(math)?;
            match undefined(&minor) {
                Some(false) => {}
                _ => {
                    undecided = true;
                    continue;
                }
            }
            match minor.simplify().is_zero() {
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
    let (nrows, ncols) = m.shape();
    if r == 0 || r > nrows || r > ncols {
        return Ok(false);
    }
    let row_sets = combinations(nrows, r);
    let col_sets = combinations(ncols, r);
    if row_sets.len() * col_sets.len() > MAX_SYMBOLIC_MINORS {
        return Ok(false);
    }
    for rows in &row_sets {
        for cols in &col_sets {
            let minor = m.extract(rows, cols).map_err(math)?.det().map_err(math)?;
            let (numerator, _) = minor.simplify().as_numer_denom();
            if numerator.free_symbols().is_empty() && numerator.is_zero() == Some(false) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The `r`×`r` minor of `m` at the independent rows and columns, simplified.
fn pivot_minor(m: &Matrix, rows: &[usize], cols: &[usize]) -> Result<Ex, EngineError> {
    Ok(m.extract(rows, cols)
        .map_err(math)?
        .det()
        .map_err(math)?
        .simplify())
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
        condition: present(from_ex(&numerator)?),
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

/// Push the candidate of a denominator of `entry`'s value: the result is undefined where the
/// denominator vanishes. A denominator of one gives nothing.
fn push_denominator(
    candidates: &mut Vec<Candidate>,
    ctx: &Context,
    entry: &Ex,
) -> Result<(), EngineError> {
    let (_, denominator) = entry.simplify().as_numer_denom();
    if denominator == ctx.int(1) {
        return Ok(());
    }
    push_candidate(candidates, &denominator)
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

/// Whether an eigenvalue holds a radical or a `RootOf` — where substituting and re-solving
/// would be expensive, so no values are named.
fn holds_expensive_eigenvalue(expr: &Expr) -> bool {
    expr.any(|node| match node {
        Expr::Node(Head::Fn(name), _) if name.as_str() == ROOT_OF => true,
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
    let mut seen: Vec<Expr> = Vec::new();
    exprs.retain(|expr| {
        if seen.contains(expr) {
            false
        } else {
            seen.push(expr.clone());
            true
        }
    });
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
