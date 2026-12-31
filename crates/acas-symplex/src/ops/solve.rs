//! Solve: one entry per solution. A linear system is answered with its generic solution —
//! unique, parametric with the free unknowns as arbitrary constants `@1`, `@2`, …, or
//! inconsistent — and a single equation that is an identity answers the values where the typed
//! equation holds: the domain as interval pieces when a real condition applies, otherwise one
//! entry naming the excluded values, and `unknown = @1` when there are none (see
//! [`super::identity`]). A solution
//! outside what the request declares for its unknown, where the typed equation is undefined, or
//! where it is not real for an unknown declared real or narrower, is left out and counted in the message (see
//! [`super::declared`], [`super::conditions`]). A lone inequality is solved piece by piece
//! (see [`super::inequality`]), a lone chain, a list holding an inequality or a chain, and a
//! condition joined by `and`/`or` as a system of relations in one unknown (see
//! [`super::inequality_system`]).

use acas_i18n::Text;
use std::collections::BTreeSet;

use acas_engine::{
    Capability, Domain, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind,
    SimplifyOptions,
};
use acas_expr::build::{add, div, eq, int, mul, neg, node, sym, vector};
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head, Name};
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::errors::{ErrorKind, SymplexError};
use symplex::expr::Ex;
use symplex::polysys::{LinearSolution, linsolve, solve_system_ex};

use super::angle_scale::AngleScale;
use super::conditions::{of, on_parameters, with_parameter_conditions};
use super::declared::{Declared, check_solutions, declared_answer};
use super::identity;
use super::log_constants::present_value;
use crate::context::{
    declare, declare_except, declare_forced, free_names, from_ex, has_free_variable, math,
    new_context, single_var, target_vars, to_ex,
};
use crate::present::{contains_sym, present};

use super::matrix::{holds_list, is_matrix};
use super::{poly_roots, rational, same_shape_cells};

/// The matrix functions that evaluate, with parameters, to their value for general parameters:
/// their pivots are taken to be nonzero, which a special value of a parameter can break.
pub(crate) const GENERIC_CALLS: [&str; 4] = ["rank", "nullspace", "row_reduce", "eigenvectors"];

/// The warning of a solution list that a periodic equation leaves partial.
pub(crate) const PERIODIC_WARNING: &str =
    "periodic equation: only its principal solutions are listed; try General solve";

/// The functions whose call with the unknown inside makes an equation periodic in the complex
/// domain: the exponential and the hyperbolic functions, each with an imaginary period.
/// Symplex canonicalises `e^x` to `exp(x)` and the reciprocal hyperbolics (`coth`, `sech`,
/// `csch`) to quotients of the plain forms, so the plain names cover them.
pub(crate) const COMPLEX_PERIODIC_FUNCTIONS: [&str; 4] = ["exp", "sinh", "cosh", "tanh"];

/// The kind of periodicity of an equation in the unknown: an angle function involving the
/// unknown, or the complex-domain cases alone — the two carry different warnings, an interval
/// listing real solutions only.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PeriodicKind {
    /// An angle function involves the unknown.
    Angle,
    /// Only the complex-domain cases make the equation periodic.
    ComplexOnly,
}

/// [`PERIODIC_WARNING`] as a text.
pub(crate) fn periodic_warning() -> Text {
    Text::new("msg-engine-periodic", PERIODIC_WARNING)
}

/// The refusal of `≠` where it stays unsolved: on its own, among a system's equations, in
/// several unknowns — a relation system in one unknown solves it as two inequalities (see
/// [`super::inequality_system::condition_set`]).
pub(crate) fn ne_refusal() -> EngineError {
    EngineError::Unsupported(Text::new("msg-engine-ne", NE_REFUSAL))
}

/// The refusal of a system with an inequality (see [`SYSTEM_INEQUALITY_REFUSAL`]).
pub(crate) fn system_inequality_refusal() -> EngineError {
    EngineError::Unsupported(Text::new(
        "msg-engine-system-inequality",
        SYSTEM_INEQUALITY_REFUSAL,
    ))
}

/// The refusal of an `or` condition in several unknowns: a region is one intersection of
/// half-spaces, which a union of conditions is not (see [`OR_ONE_UNKNOWN_REFUSAL`]).
pub(crate) fn or_one_unknown_refusal() -> EngineError {
    EngineError::Unsupported(Text::new(
        "msg-engine-or-one-unknown",
        OR_ONE_UNKNOWN_REFUSAL,
    ))
}

/// The refusal of `≠` where it stays unsolved (see [`ne_refusal`]).
pub(crate) const NE_REFUSAL: &str = "solving ≠ is not available yet";

/// The refusal of a system with an inequality: an inequality among a system's equations, or
/// a relation system without exactly one unknown.
pub(crate) const SYSTEM_INEQUALITY_REFUSAL: &str =
    "solving a system with an inequality is not available yet";

/// The refusal of an `or` condition in several unknowns (see [`or_one_unknown_refusal`]).
pub(crate) const OR_ONE_UNKNOWN_REFUSAL: &str = "solve takes `or` with one unknown only";

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Solve)]
}

/// Solves `expr`: a vector is a system of equations, an equality or an inequality of two
/// vectors is zipped into one system element by element (see [`vector_equation`],
/// [`vector_relation`]), one of two matrices cell by cell (see [`matrix_equation`]), anything
/// else a single equation — a lone inequality (`<`, `≤`, `>`, `≥`) between scalars is solved
/// piece by piece instead (see [`super::inequality::solve_inequality`]), a lone chain as the
/// conjunction of its two relations (see [`super::inequality_system::solve_chain`]), a
/// condition joined by `and`/`or` and a vector holding an inequality, a chain or such a
/// condition as a system of relations — in one unknown (see
/// [`super::inequality_system::solve_relations`]), in several unknowns the corner points of
/// the region (see [`super::region`]), an `and` reading as a list and an `or` refused (see
/// [`or_one_unknown_refusal`]). See [`solve_equation`] and [`solve_system`].
///
/// `asked` is `expr` before evaluation. Without `vars`, its names are unknowns of a vector or
/// matrix equality too: evaluating a product drops a name whose coefficients are all zero.
///
/// An expression holding a `piecewise` condition with an undefined side — the equation, any
/// equation of a system, an inequality — is answered as typed, as the single result: the
/// condition has no truth value, and symplex would decide it (see
/// [`super::piecewise::holds_undefined`]).
pub(crate) fn run(
    expr: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    run_with_analysis(expr, asked, vars, settings, &mut SolveFindings::default())
}

/// [`run`], handing the built system the special-values analysis reads (see
/// [`super::special_values::solve_warning`]) to `analysis`: the very equations and unknowns
/// the operation built and solved, so the analysis reads them instead of building the request
/// a second time. Left `None` when the request takes a path the analysis does not read — an
/// echoed equation, an identity, a system the general solver answers.
pub(crate) fn run_with_analysis(
    expr: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
    findings: &mut SolveFindings,
) -> EngineResponse {
    if super::piecewise::holds_undefined(expr, settings)
        || super::piecewise::holds_undefined(asked, settings)
    {
        return Ok(EngineOutput {
            results: vec![asked.clone()],
            note: None,
            warning: None,
        });
    }
    match expr {
        // A list of equations takes its names from what evaluating leaves.
        Expr::Node(Head::Vector, _) => solve_system(expr, expr, vars, settings, findings),
        // A lone chain is the conjunction of its two relations.
        Expr::Node(Head::Chain(_), _) => super::inequality_system::solve_chain(
            expr,
            asked,
            vars,
            settings,
            &mut findings.holds_where,
        ),
        // A condition joined by `and`/`or` is a system of relations.
        Expr::Node(Head::And | Head::Or, _) => super::inequality_system::solve_relations(
            expr,
            asked,
            vars,
            settings,
            &mut findings.holds_where,
        ),
        Expr::Node(head, children) if *head == Head::Eq => match children.as_slice() {
            [lhs, rhs]
                if matches!(lhs, Expr::Node(Head::Matrix, _))
                    || matches!(rhs, Expr::Node(Head::Matrix, _)) =>
            {
                solve_system(&matrix_equation(lhs, rhs)?, asked, vars, settings, findings)
            }
            [lhs, rhs] if is_vector(lhs) || is_vector(rhs) => {
                solve_system(&vector_equation(lhs, rhs)?, asked, vars, settings, findings)
            }
            _ => solve_equation(expr, vars, settings, solve_periodic_warning, findings),
        },
        // A lone relation between vectors holds element by element, like a vector equation.
        Expr::Node(head, children) if matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge) => {
            match children.as_slice() {
                [lhs, rhs] if is_vector(lhs) || is_vector(rhs) => solve_system(
                    &vector_relation(lhs, rhs, head)?,
                    asked,
                    vars,
                    settings,
                    findings,
                ),
                _ => solve_equation(expr, vars, settings, solve_periodic_warning, findings),
            }
        }
        _ => solve_equation(expr, vars, settings, solve_periodic_warning, findings),
    }
}

/// Solve's own periodic warning: the same text for every kind of periodicity.
fn solve_periodic_warning(_: PeriodicKind) -> Text {
    periodic_warning()
}

/// Refuses the one unknown of `vars` when a single equation does not hold it while it holds other
/// names: the answer "no solutions" would be about another question. `asked` is the equation
/// before evaluation, so an unknown that cancels while a determinant is evaluated still occurs,
/// and so does one that evaluating brings in, such as the variable of `charpoly`. `evaluated`
/// also tells an equation from a system, whose unheld unknowns are arbitrary constants.
pub(crate) fn refuse_absent_unknown(
    asked: &Expr,
    evaluated: &Expr,
    vars: &[Name],
) -> Result<(), EngineError> {
    let [unknown] = vars else {
        return Ok(());
    };
    let system = match evaluated {
        Expr::Node(Head::Vector, _) => true,
        Expr::Node(Head::Eq, sides) => sides.iter().any(is_matrix),
        _ => false,
    };
    let names = free_names(asked);
    let occurs = |names: &BTreeSet<&str>| names.contains(unknown.as_str());
    if system || names.is_empty() || occurs(&names) || occurs(&free_names(evaluated)) {
        return Ok(());
    }
    let unknown = unknown.as_str();
    Err(EngineError::Unsupported(text!(
        "msg-engine-not-occur",
        "{unknown} does not occur in the equation",
        unknown
    )))
}

/// The first variable of `relation` held by a call of [`GENERIC_CALLS`], and that call's name:
/// the call's value is only the one for general values of the variable. `None` when every such
/// call is of numbers.
pub(crate) fn parameter_of_a_generic_call(relation: &Expr) -> Option<(&str, &str)> {
    unknown_inside_generic_call(relation, &target_vars(relation, &[]))
}

/// Refuses the equation that holds an unknown inside a call of [`GENERIC_CALLS`]: a solution
/// for a special value of the unknown would answer a different question. `vars` names the
/// unknowns; with none named, every free variable of `expr` is one — the constants (`pi`, `e`,
/// `i`) are not. The check reads the equation as asked, before the operand evaluation that
/// replaces the call by its value.
pub(crate) fn refuse_unknown_inside_generic_call(
    expr: &Expr,
    vars: &[Name],
) -> Result<(), EngineError> {
    let unknowns = target_vars(expr, vars);
    let Some((unknown, call)) = unknown_inside_generic_call(expr, &unknowns) else {
        return Ok(());
    };
    Err(EngineError::Unsupported(text!(
        "msg-engine-unknown-inside",
        "cannot solve for {unknown} inside {call}: its value is the one for general {unknown}",
        unknown,
        call
    )))
}

/// The first call of [`GENERIC_CALLS`] in `expr`, searched pre-order, whose arguments hold one
/// of `unknowns` — the unknown and the call's name; `None` when no call holds one.
fn unknown_inside_generic_call<'a>(
    expr: &'a Expr,
    unknowns: &BTreeSet<&str>,
) -> Option<(&'a str, &'a str)> {
    if let Expr::Node(Head::Fn(name), _) = expr
        && GENERIC_CALLS.contains(&name.as_str())
        && let Some(unknown) = free_names(expr)
            .into_iter()
            .find(|free| unknowns.contains(*free))
    {
        return Some((unknown, name.as_str()));
    }
    let Expr::Node(_, children) = expr else {
        return None;
    };
    children
        .iter()
        .find_map(|child| unknown_inside_generic_call(child, unknowns))
}

/// True when `expr` is a vector.
pub(crate) fn is_vector(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Vector, _))
}

/// The system of a vector equality `lhs = rhs`: the sides zipped element by element into
/// `[l1 = r1, l2 = r2, …]`, solved as one system (see [`vector_pairs`]).
fn vector_equation(lhs: &Expr, rhs: &Expr) -> Result<Expr, EngineError> {
    Ok(system_of(vector_pairs(lhs, rhs, Shape::Equation)?))
}

/// The system of a vector relation `lhs head rhs` (an inequality): the sides zipped element by
/// element into `[l1 head r1, l2 head r2, …]`, solved as one system (see [`vector_pairs`]).
fn vector_relation(lhs: &Expr, rhs: &Expr, head: &Head) -> Result<Expr, EngineError> {
    Ok(vector(
        vector_pairs(lhs, rhs, Shape::Relation)?
            .map(|(l, r)| node(head.clone(), vec![l.clone(), r.clone()]))
            .collect(),
    ))
}

/// What a vector's two sides make.
#[derive(Clone, Copy)]
pub(crate) enum Shape {
    Equation,
    Relation,
}

/// The element-wise pairs of a vector `what` between two vectors of equal length:
/// `(l1, r1), (l2, r2), …`. Both sides must be vectors of equal length — a vector against a
/// scalar has no element-wise pairing — and are refused otherwise.
pub(crate) fn vector_pairs<'a>(
    lhs: &'a Expr,
    rhs: &'a Expr,
    what: Shape,
) -> Result<impl Iterator<Item = (&'a Expr, &'a Expr)> + 'a, EngineError> {
    let (Expr::Node(Head::Vector, l), Expr::Node(Head::Vector, r)) = (lhs, rhs) else {
        return Err(EngineError::Unsupported(match what {
            Shape::Equation => text!(
                "msg-engine-vector-equation-scalar",
                "cannot solve a vector equation against a scalar"
            ),
            Shape::Relation => text!(
                "msg-engine-vector-relation-scalar",
                "cannot solve a vector relation against a scalar"
            ),
        }));
    };
    if l.len() != r.len() {
        let (left, right) = (l.len(), r.len());
        let (what, id) = match what {
            Shape::Equation => ("equation", "msg-engine-vector-equation-lengths"),
            Shape::Relation => ("relation", "msg-engine-vector-relation-lengths"),
        };
        let english = format!("vector {what} sides have different lengths ({left} vs {right})");
        return Err(EngineError::Unsupported(
            Text::new(id, english)
                .arg("left", left.to_string())
                .arg("right", right.to_string()),
        ));
    }
    Ok(l.iter().zip(r))
}

/// The system `[l1 = r1, l2 = r2, …]` of the paired sides.
fn system_of<'a>(pairs: impl IntoIterator<Item = (&'a Expr, &'a Expr)>) -> Expr {
    vector(
        pairs
            .into_iter()
            .map(|(l, r)| eq(l.clone(), r.clone()))
            .collect(),
    )
}

/// How a message names the shape of a vector or matrix; `None` for a scalar.
fn shape_name(expr: &Expr) -> Option<Text> {
    match expr {
        Expr::Node(Head::Vector, items) => {
            let length = items.len();
            Some(text!(
                "msg-engine-shape-vector",
                "vector of {length}",
                length
            ))
        }
        Expr::Node(Head::Matrix, rows) => match rows.first() {
            Some(Expr::Node(_, cells)) => {
                Some(Text::plain(format!("{}x{}", rows.len(), cells.len())))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The system of a matrix equality `lhs = rhs`: the cells paired row by row. Both sides must
/// be matrices of one shape.
fn matrix_equation(lhs: &Expr, rhs: &Expr) -> Result<Expr, EngineError> {
    let (Some(left), Some(right)) = (shape_name(lhs), shape_name(rhs)) else {
        return Err(EngineError::Unsupported(text!(
            "msg-engine-matrix-scalar",
            "cannot solve a matrix equation against a scalar"
        )));
    };
    let cells = same_shape_cells(lhs, rhs).ok_or_else(|| {
        let english = format!("matrix equation sides have different shapes ({left} vs {right})");
        EngineError::Unsupported(
            Text::new("msg-engine-matrix-shapes", english)
                .arg("left", left)
                .arg("right", right),
        )
    })?;
    Ok(system_of(cells))
}

/// The built input of a single-equation solve, handed to the special-values analysis (see
/// [`super::special_values::solve_warning`]) so the analysis reads the same equation in the
/// same context.
struct BuiltEquation {
    /// The context the equation's names are declared in.
    ctx: Context,
    /// The equation as `lhs - rhs`.
    equation_ex: Ex,
    /// The unknown as a symbol of `ctx`.
    var: Ex,
    /// Whether the one-`abs` path keeps the unknown real (see [`solve_equation`]).
    real_abs: bool,
}

/// Builds the input of a single-equation solve (see [`BuiltEquation`]): a fresh context with
/// the equation's names declared, the equation as `lhs - rhs`, and the unknown's symbol. One
/// absolute value over the reals is two linear branches, so the unknown keeps real; declared
/// complex, `abs(x - 1) = 3` is a circle symplex cannot list. A request that declares the
/// unknown with a range or integer gets it plain real instead: symplex would enforce the
/// declaration silently and drop roots the filter counts.
fn build_equation(
    expr: &Expr,
    unknown: &str,
    equation_ast: &Equation<'_>,
    settings: &EvalSettings,
) -> Result<BuiltEquation, EngineError> {
    let ctx = new_context();
    let real_abs = abs_calls(expr) == 1 && settings.domain == Domain::Real;
    if real_abs {
        match Declared::of(settings, unknown) {
            Some(declared) if declared.narrows() => {
                declare_forced(&ctx, expr, settings, unknown, &[Assumption::Real])?;
            }
            _ => declare(&ctx, expr, settings)?,
        }
    } else {
        declare_except(&ctx, expr, settings, &[unknown])?;
    }
    let equation_ex = equation_ast.to_ex(&ctx)?;
    let var = ctx.symbol(unknown);
    Ok(BuiltEquation {
        ctx,
        equation_ex,
        var,
        real_abs,
    })
}

/// The built system of a single-equation request, for the special-values analysis (see
/// [`super::special_values::solve_warning`]): the equation and unknown in `ctx`, and the free
/// names that are not the unknown as parameters. The gate is untried, since no `linsolve` runs
/// for one equation.
pub(crate) fn single_analysis(
    expr: &Expr,
    unknown: &str,
    ctx: Context,
    equation_ex: Ex,
    var_ex: Ex,
) -> SystemAnalysis {
    let excluded = on_parameters(&ctx, &of(expr), &BTreeSet::from([unknown]));
    SystemAnalysis {
        input: SystemInput {
            ctx,
            unknowns: vec![unknown.to_owned()],
            equations: vec![equation_ex],
            var_exs: vec![var_ex],
            parameters: free_names(expr)
                .into_iter()
                .filter(|name| *name != unknown)
                .map(str::to_owned)
                .collect(),
            excluded,
        },
        gate: Gate::Untried,
    }
}

/// Solves one equation for the unknown — the one targeted variable (see [`unknown_of`]). An
/// `Eq` relation `l = r` is solved as `l - r = 0`, a non-relation expression as `e = 0`. A lone
/// inequality (`<`, `≤`, `>`, `≥`) is handed to [`super::inequality::solve_inequality`] before
/// anything else, a lone chain to [`super::inequality_system::solve_chain`] (from [`run`]);
/// `≠` is refused (see [`equation`]). The equation and its context are built by
/// [`build_equation`]: the unknown is declared complex in either domain, so its complex roots
/// are found in the real domain too. An identity — an equation that simplifies to `0 = 0` —
/// answers the values where the typed equation holds (see [`super::identity`]).
/// Every root gives one `unknown = root` result, in symplex's order; no solution gives an empty
/// result with a note. The roots are answered through what the request declares for the unknown
/// (see [`super::declared`]). When symplex refuses the equation (`ComputationFailed` — a cubic or
/// quartic with symbolic coefficients), the polynomial is factored and each factor solved (see
/// [`poly_roots::symbolic_poly_roots`]); when that gives not all the roots, the original
/// error stands. When symplex succeeds with an incomplete answer — fewer distinct roots
/// than the polynomial's distinct irreducible factors add up to in degree — it is distrusted
/// and redone the same way (see [`poly_roots::complete_roots`]); when that finds no roots,
/// symplex's own answer stands. When symplex refuses the equation and
/// [`poly_roots::symbolic_poly_roots`] finds no roots either — no formula gives them (degree
/// above 4 once reduced, Abel–Ruffini) or the equation is not a polynomial — the equation is
/// solved in a scaled unknown where that applies (see [`scaled_roots`]). When neither gives
/// roots, the set `solve_as_set` gives is read for roots that hold only under a condition on
/// the other letters, answered as `unknown = piecewise(root, condition)` entries through
/// [`declared_answer`] like plain roots (see [`super::conditional_roots`]); a set with no
/// accepted shape, a condition that mentions the unknown or one that cannot be read echo the
/// equation as one result entry instead of an error (see [`echo_entry`]), the unreadable
/// condition with the advice to declare signs.
/// Solutions of an equation that is periodic in the unknown (see [`periodic_kind`]) are only
/// the principal ones, and carry the warning `periodic_warning` gives their kind — Solve's own
/// text, or General solve's own when it falls back here. A nested periodic equation (see
/// [`nested_periodic`]) with no principal root is echoed unsolved rather than answered with no
/// solutions (see [`echo_entry`]).
/// An equation with exactly one `abs` call in the real domain keeps the unknown real (see
/// [`build_equation`]), so symplex solves both branches; every root is checked against the
/// equation (see [`checked_abs_roots`]).
pub(crate) fn solve_equation(
    expr: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
    periodic_warning: fn(PeriodicKind) -> Text,
    findings: &mut SolveFindings,
) -> EngineResponse {
    // A lone inequality is solved piece by piece, not as an equation.
    if let Expr::Node(head, _) = expr
        && matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge)
    {
        return super::inequality::solve_inequality(
            expr,
            vars,
            settings,
            &mut findings.holds_where,
        );
    }
    let unknown = unknown_of(expr, vars)?;
    // The sides are decided before the context is created (error precedence): `≠` is refused
    // even when declaring the unknown would fail.
    let equation_ast = equation(expr)?;
    refuse_held_list(expr)?;
    let built = build_equation(expr, unknown, &equation_ast, settings)?;
    let ctx = &built.ctx;
    let equation_ex = &built.equation_ex;
    let var = &built.var;
    let real_abs = built.real_abs;
    let simplified = equation_ex.simplify();
    // An identity `0 = 0` answers the values of the unknown where the typed equation holds.
    if simplified.is_zero_structural() {
        let values = identity::identity_answer(expr, unknown, settings);
        let holds_where = &mut findings.holds_where;
        return with_parameter_conditions(values, expr, &[unknown], settings, holds_where);
    }
    let roots = match found_roots(equation_ex, var)? {
        Some(roots) => roots,
        None => match scaled_roots(ctx, expr, unknown)? {
            Some(roots) => roots,
            None => {
                // Roots that hold only for some values of the other letters, with their
                // conditions (see [`super::conditional_roots`]); a set with no accepted
                // shape echoes instead.
                if let Some(response) = super::conditional_roots::answer(
                    equation_ex,
                    var,
                    unknown,
                    &equation_ast,
                    expr,
                    settings,
                    findings,
                )? {
                    return response;
                }
                return echo_response(&equation_ast, equation_ex, var);
            }
        },
    };
    let roots = if real_abs {
        match checked_abs_roots(&equation_ast, unknown, roots, settings)? {
            Some(roots) => roots,
            None => return echo_response(&equation_ast, equation_ex, var),
        }
    } else {
        roots
    };
    // The roots against the request's own declaration of the unknown and the equation's
    // conditions (see [`super::declared`], [`super::conditions`]).
    let complex = super::declared::complex_for(settings, unknown);
    let kind = periodic_kind(&simplified, unknown, complex);
    // A nested periodic equation with no principal root still has its other branches: echo it
    // rather than answer with no solutions.
    if roots.is_empty()
        && kind.is_some()
        && from_ex(&simplified).is_ok_and(|expr| nested_periodic(&expr, unknown))
    {
        return echo_response(&equation_ast, equation_ex, var);
    }
    let periodic = kind.map(periodic_warning);
    let response = declared_answer(
        settings,
        unknown,
        roots,
        periodic.as_ref(),
        expr,
        &mut findings.holds_where,
        solution_output,
    );
    // Hand the built equation to the special-values analysis (see
    // [`super::special_values::solve_warning`]), for an empty answer and a solved one alike:
    // the operation runs no `linsolve`, so the analysis runs it on this very equation.
    findings.system = Some(single_analysis(
        expr,
        unknown,
        built.ctx,
        built.equation_ex,
        built.var,
    ));
    response
}

/// The roots of `equation_ex = 0`, empty when there is no solution. `None` when symplex
/// refuses the equation and our own polynomial roots find none either, or when the roots can
/// only be written with one of symplex's own symbols.
fn found_roots(equation_ex: &Ex, var: &Ex) -> Result<Option<Vec<Ex>>, EngineError> {
    let roots = roots_as_written(equation_ex, var)?;
    if roots.as_deref().is_none_or(readable) {
        return Ok(roots);
    }
    // A half-angle substitution binds its `RootOf` roots to such a symbol; the simplified form
    // of the equation is solved without it.
    let simplified = equation_ex.simplify();
    if simplified == *equation_ex {
        return Ok(None);
    }
    Ok(roots_as_written(&simplified, var)?.filter(|roots| readable(roots)))
}

/// Whether the values can be written as input: none mentions a symbol starting with `_`.
pub(crate) fn readable(values: &[Ex]) -> bool {
    !values.iter().any(|value| {
        from_ex(value).is_ok_and(|expr| {
            expr.any(|node| matches!(node, Expr::Sym(name) if name.as_str().starts_with('_')))
        })
    })
}

/// [`found_roots`] of the equation in the form given. When symplex refuses the form and the
/// polynomial roots find none, the combined form is tried: a sum of quotients symplex refuses
/// as written can solve as one fraction (`log(x, 2) = log(2x+1, 2)` reads `ln(x)/ln(2) -
/// ln(2x+1)/ln(2)` as written and `(ln(x) - ln(2x+1))/ln(2)` combined).
fn roots_as_written(equation_ex: &Ex, var: &Ex) -> Result<Option<Vec<Ex>>, EngineError> {
    let mut none_found = false;
    let roots = or_no_solution(
        || match equation_ex.solve(var) {
            Err(e @ SymplexError::ComputationFailed { .. }) => {
                let combined = || {
                    let combined = equation_ex.ratsimp();
                    (combined != *equation_ex)
                        .then(|| combined.solve(var).ok())
                        .flatten()
                };
                match poly_roots::symbolic_poly_roots(equation_ex, var).or_else(combined) {
                    Some(roots) => Ok(roots),
                    None => {
                        none_found = true;
                        Err(e)
                    }
                }
            }
            Ok(roots) => Ok(poly_roots::complete_roots(equation_ex, var, &roots).unwrap_or(roots)),
            Err(e) => Err(e),
        },
        math,
    );
    match roots {
        Ok(roots) => Ok(Some(roots)),
        Err(EngineError::Math(_) | EngineError::TooLarge(_)) if none_found => Ok(None),
        Err(e) => Err(e),
    }
}

/// The principal solutions of an equation solvable only in a scaled unknown (see
/// [`AngleScale`]), in a context that has the unknown declared.
fn scaled_roots(ctx: &Context, expr: &Expr, unknown: &str) -> Result<Option<Vec<Ex>>, EngineError> {
    let Some(scale) = AngleScale::of(expr, unknown) else {
        return Ok(None);
    };
    let equation_ex = equation(&scale.equation)?.to_ex(ctx)?;
    // A scaled equation symplex cannot take leaves the answer to the one as written.
    match found_roots(&equation_ex, &ctx.symbol(unknown)) {
        Ok(Some(roots)) => Ok(Some(scale.unscale(ctx, &roots)?)),
        Ok(None)
        | Err(EngineError::Math(_) | EngineError::TooLarge(_) | EngineError::Unsupported(_)) => {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// One `unknown = value` result per value, in the order given, with no note and no warning.
pub(crate) fn solution_output(unknown: &str, values: &[Ex]) -> EngineResponse {
    let results = values
        .iter()
        .map(|value| solution_entry(unknown, value))
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(EngineOutput {
        results,
        note: None,
        warning: None,
    })
}

/// The argument or exponent of `node` holding the unknown, with the node's kind, when `node`
/// is a periodic call or constant-base power holding the unknown: a call of an angle function
/// or of [`COMPLEX_PERIODIC_FUNCTIONS`] with the unknown in an argument, or a power whose
/// exponent holds the unknown and whose base does not — `x^2` and `x^x` are not periodic,
/// their bases hold the unknown.
fn periodic_part<'a>(node: &'a Expr, unknown: &str) -> Option<(PeriodicKind, &'a Expr)> {
    match node {
        Expr::Node(Head::Fn(name), arguments) => {
            let family = if ANGLE_FUNCTIONS.contains(&name.as_str()) {
                PeriodicKind::Angle
            } else if COMPLEX_PERIODIC_FUNCTIONS.contains(&name.as_str()) {
                PeriodicKind::ComplexOnly
            } else {
                return None;
            };
            arguments
                .iter()
                .find(|argument| contains_sym(argument, unknown))
                .map(|argument| (family, argument))
        }
        Expr::Node(Head::Pow, sides) => match sides.as_slice() {
            [base, exponent] if contains_sym(exponent, unknown) && !contains_sym(base, unknown) => {
                Some((PeriodicKind::ComplexOnly, exponent))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The kind of periodicity of an equation in the unknown, if any: its simplified form
/// `simplified` (`l - r`) has the unknown inside a periodic call or constant-base power (see
/// [`periodic_part`]). Angle calls count in any domain; the exponential, hyperbolic and
/// constant-base cases count in the complex domain (`complex`), and in any domain when the
/// argument or exponent holds the imaginary unit as well as the unknown: `exp(i*x)` has the
/// real period 2*pi in a real unknown. A form that does not convert back reads as not periodic.
pub(crate) fn periodic_kind(simplified: &Ex, unknown: &str, complex: bool) -> Option<PeriodicKind> {
    let expr = from_ex(simplified).ok()?;
    if expr.any(|node| matches!(periodic_part(node, unknown), Some((PeriodicKind::Angle, _)))) {
        return Some(PeriodicKind::Angle);
    }
    expr.any(|node| {
        matches!(
            periodic_part(node, unknown),
            Some((PeriodicKind::ComplexOnly, part)) if complex || contains_sym(part, "i")
        )
    })
    .then_some(PeriodicKind::ComplexOnly)
}

/// Whether `expr` nests a periodic call or constant-base power holding the unknown inside the
/// argument or exponent of another one: `exp(exp(x))` nests, `exp(x)` does not.
fn nested_periodic(expr: &Expr, unknown: &str) -> bool {
    expr.any(|node| {
        periodic_part(node, unknown)
            .is_some_and(|(_, part)| part.any(|inner| periodic_part(inner, unknown).is_some()))
    })
}

/// What a solve leaves for the engine to word its parameter warnings from.
#[derive(Default)]
pub(crate) struct SolveFindings {
    /// The built system, when the request has one (see [`SystemAnalysis`]).
    pub(crate) system: Option<SystemAnalysis>,
    /// The values on parameters that must not vanish where the answer holds, and that the
    /// answer does not show (see [`super::conditions::holds_only_where`]).
    pub(crate) holds_where: Vec<Expr>,
}

/// The built system of a solve request, handed to the special-values analysis (see
/// [`super::special_values::solve_warning`]) so the analysis reads the very equations and
/// unknowns the operation built and solved instead of building the request a second time.
pub(crate) struct SystemAnalysis {
    /// The built system.
    pub(crate) input: SystemInput,
    /// The operation's own `linsolve` answer on the system, which decides the analysis gate:
    /// `Inconsistent` or `Solved` where the operation ran `linsolve` and it answered so,
    /// `Untried` where the request runs no `linsolve` — a single equation — and the analysis
    /// runs the gate itself.
    pub(crate) gate: Gate,
}

/// The operation's own `linsolve` answer on a handed-over system (see [`SystemAnalysis`]).
pub(crate) enum Gate {
    /// The operation ran `linsolve` and it answered Inconsistent: the gate is decided.
    Inconsistent,
    /// The operation ran `linsolve` and it answered a solution: the gate is decided.
    Solved,
    /// The request runs no `linsolve`: the analysis runs the gate itself.
    Untried,
}

/// The built input of a system solve, handed to the special-values analysis (see
/// [`super::special_values::solve_warning`]) so the analysis reads the same equations and
/// unknowns: the context the names are declared in, the equations as `lhs - rhs`, the
/// unknowns in the user's order (as names and as symbols), and the parameters — the free
/// names that are not unknowns.
pub(crate) struct SystemInput {
    /// The context the system's names are declared in.
    pub(crate) ctx: Context,
    /// The unknowns, in the user's order.
    pub(crate) unknowns: Vec<String>,
    /// The equations, each as `lhs - rhs`.
    pub(crate) equations: Vec<Ex>,
    /// The unknowns as symbols of `ctx`, in the user's order.
    pub(crate) var_exs: Vec<Ex>,
    /// The parameters: the free names of the system and of `asked` that are not unknowns, in
    /// name order.
    pub(crate) parameters: Vec<String>,
    /// The values on parameters alone that must not vanish for the typed equations to be
    /// defined (see [`on_parameters`]).
    pub(crate) excluded: Vec<Ex>,
}

impl SystemInput {
    /// The unknowns as symbols, reversed: symplex frees the last unknown of the list it is
    /// given, so `linsolve` is called with the user's order reversed and the first of the
    /// user's list is freed instead.
    pub(crate) fn reversed_var_exs(&self) -> Vec<Ex> {
        self.var_exs.iter().rev().cloned().collect()
    }
}

/// Whether a vector's items hold an inequality, a chain or a condition joined by `and`/`or` —
/// a system of relations, solved by [`super::inequality_system::solve_relations`] instead of
/// as a system of equations.
fn holds_relation_item(items: &[Expr]) -> bool {
    items.iter().any(|item| {
        matches!(item, Expr::Node(head, _) if matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge | Head::Chain(_) | Head::And | Head::Or))
    })
}

/// Builds the input of a system solve (see [`SystemInput`]). Each element of an
/// equation-only vector is one equation: an `Eq` relation `l = r` becomes `l - r`, a
/// non-relation expression `e` becomes `e = 0`, any other relation is refused — `≠` on its
/// own (see [`equation`]). The unknowns are the names of `vars` in order when it is not
/// empty, else all free variables of the vector and of `asked` (alphabetical); they are
/// declared complex in either domain, like a single equation's unknown. When there are more
/// names than equations without a choice of `vars`, the unknowns must be named, so the
/// system is refused with an `Unsupported` error instead of an answer about the wrong
/// variables.
fn build_system(
    system: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> Result<SystemInput, EngineError> {
    let Expr::Node(Head::Vector, items) = system else {
        return Err(EngineError::Internal(
            "a system of equations is a vector".into(),
        ));
    };
    // The free names of the system and of `asked`, `asked` counting because evaluating can
    // drop a name whose coefficients are all zero: the unknowns when no `vars` are named,
    // and the parameters either way.
    let mut free = free_names(system);
    free.extend(free_names(asked));
    let unknowns: Vec<&str> = if vars.is_empty() {
        if free.len() > items.len() {
            return Err(EngineError::Unsupported(text!(
                "msg-engine-name-unknowns",
                "name the unknowns: the system has more variables than equations (use vars)"
            )));
        }
        free.iter().copied().collect()
    } else {
        vars.iter().map(Name::as_str).collect()
    };
    let ctx = new_context();
    declare_except(&ctx, system, settings, &unknowns)?;
    let mut equations = Vec::with_capacity(items.len());
    for item in items {
        let equation = equation(item)?;
        refuse_held_list(item)?;
        equations.push(equation.to_ex(&ctx)?);
    }
    let var_exs: Vec<Ex> = unknowns.iter().map(|&name| ctx.symbol(name)).collect();
    let parameters = free
        .iter()
        .filter(|name| !unknowns.contains(*name))
        .map(|name| (*name).to_owned())
        .collect();
    let excluded = on_parameters(&ctx, &of(system), &unknowns.iter().copied().collect());
    Ok(SystemInput {
        excluded,
        ctx,
        unknowns: unknowns.iter().map(|name| (*name).to_owned()).collect(),
        equations,
        var_exs,
        parameters,
    })
}

/// Solves a system — a vector of equations.
/// A vector holding an inequality, a chain or a condition joined by `and`/`or` is handed to
/// [`super::inequality_system::solve_relations`] instead: a system of relations, solved in one
/// unknown piece by piece and in several unknowns with the corner points of the region (see
/// [`super::region`]). The equations and unknowns are built by [`build_system`].
///
/// A linear system is answered first with its generic solution (see [`linear_solution`]):
/// `linsolve` is tried before the general path, with the unknowns reversed — symplex frees the
/// last unknown of the list it is given, the first of the user's list is freed instead — and one result
/// `vector([v1 = value1, v2 = value2, …])` comes back in the user's unknown order, free
/// unknowns as arbitrary constants `@1`, `@2`, …; an inconsistent system gives an empty
/// result with a note. Any `linsolve` error — a nonlinear system or an undecided pivot — falls
/// through to the general path. Every solution of the general path gives one result
/// `vector([v1 = value1, v2 = value2, …])` in the unknowns' order; no solution gives an empty
/// result with a note. Each solution is answered through the unknowns' declarations (see
/// [`super::declared`]).
fn solve_system(
    system: &Expr,
    asked: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
    findings: &mut SolveFindings,
) -> EngineResponse {
    let Expr::Node(Head::Vector, items) = system else {
        return Err(EngineError::Internal(
            "a system of equations is a vector".into(),
        ));
    };
    // A list holding an inequality, a chain or a joined condition is a system of relations.
    if holds_relation_item(items) {
        return super::inequality_system::solve_relations(
            system,
            asked,
            vars,
            settings,
            &mut findings.holds_where,
        );
    }
    let input = build_system(system, asked, vars, settings)?;
    let unknowns: Vec<&str> = input.unknowns.iter().map(String::as_str).collect();
    let ctx = &input.ctx;
    let equations = &input.equations;
    let var_exs = &input.var_exs;
    // The linear attempt first, with the unknowns reversed (see the function docs); the
    // pairs come back mapped to the user's order by symbol (see [`linear_solution`]).
    let reversed = input.reversed_var_exs();
    if let Ok(solution) = linsolve(equations, &reversed) {
        let inconsistent = matches!(&solution, LinearSolution::Inconsistent);
        let holds_where = &mut findings.holds_where;
        let response = linear_solution(
            ctx,
            &unknowns,
            var_exs,
            solution,
            settings,
            system,
            holds_where,
        );
        // Hand the built system to the special-values analysis (see
        // [`super::special_values::solve_warning`]), which reads this very system instead of
        // building the request again.
        let gate = if inconsistent {
            Gate::Inconsistent
        } else {
            Gate::Solved
        };
        findings.system = Some(SystemAnalysis { input, gate });
        return response;
    }
    let solutions = or_no_solution(
        || solve_system_ex(equations, var_exs),
        |error| system_error(&error, vars.is_empty()),
    )?;
    if solutions.is_empty() {
        return no_solutions();
    }
    // Each solution against the unknowns' declarations and the conditions (see
    // [`super::declared`], [`super::conditions`]).
    let candidates = solutions
        .iter()
        .map(|solution| pair_solution(&unknowns, solution))
        .collect::<Result<Vec<_>, EngineError>>()?;
    let checked = check_solutions(ctx, settings, &candidates, system);
    checked.answer(None, settings, &mut findings.holds_where, |keep| {
        let results = candidates
            .iter()
            .zip(keep)
            .filter(|(_, stays)| **stays)
            .map(|(pairs, _)| {
                let entries = pairs
                    .iter()
                    .map(|&(name, value)| solution_entry(name, value))
                    .collect::<Result<Vec<_>, EngineError>>()?;
                Ok(vector(entries))
            })
            .collect::<Result<Vec<_>, EngineError>>()?;
        Ok(EngineOutput {
            results,
            note: None,
            warning: None,
        })
    })
}

/// Why a system has no answer, in the user's terms: the solver's own messages name its
/// internals. `unnamed` says that no unknowns were given.
fn system_error(error: &SymplexError, unnamed: bool) -> EngineError {
    let message = match error.kind() {
        ErrorKind::InfiniteSolutions => {
            // A parameter taken for an unknown is what leaves such a system open.
            if unnamed {
                text!(
                    "msg-engine-system-infinite-name",
                    "this system has infinitely many solutions, which the solver cannot list; \
                     name the unknowns (use vars) so that other names count as parameters"
                )
            } else {
                text!(
                    "msg-engine-system-infinite",
                    "this system has infinitely many solutions, which the solver cannot list"
                )
            }
        }
        ErrorKind::BudgetExhausted => text!(
            "msg-engine-system-large",
            "this system is too large for the solver"
        ),
        // Undetermined also covers Unevaluable, so this arm tests the variant.
        _ if matches!(error, SymplexError::ComputationFailed { .. }) => text!(
            "msg-engine-system-shape",
            "this system cannot be solved: it is neither linear nor a polynomial system the \
             solver handles"
        ),
        _ => text!("msg-engine-system-unsolved", "this system cannot be solved"),
    };
    EngineError::Math(message)
}

/// One result of a linear system's [`linsolve`] answer, in the user's unknown order. `Unique`
/// and `Parametric` give one result `vector([v1 = value1, v2 = value2, …])`: the pairs are
/// mapped back to the user's order by symbol, each value cleaned (see [`clean_value`]). In a
/// parametric answer each free unknown becomes an arbitrary constant — `@1`, `@2`, … numbered
/// in the order of the user's unknowns (see [`arbitrary_constants`]) — substituted into every
/// value, so the free unknown's own entry reads `x = @1`. `Inconsistent` gives the "No
/// solutions found" note. The one solution is answered through the unknowns' declarations and
/// the conditions (see [`super::declared`], [`super::conditions`]).
fn linear_solution(
    ctx: &Context,
    unknowns: &[&str],
    var_exs: &[Ex],
    solution: LinearSolution,
    settings: &EvalSettings,
    system: &Expr,
    holds_where: &mut Vec<Expr>,
) -> EngineResponse {
    let (pairs, free) = match solution {
        LinearSolution::Unique(pairs) => (pairs, Vec::new()),
        LinearSolution::Parametric { solution, free } => (solution, free),
        LinearSolution::Inconsistent => return no_solutions(),
    };
    let constants = arbitrary_constants(ctx, var_exs, &free);
    // The values with the free unknowns as their arbitrary constants, in the user's order.
    let mut values: Vec<(&str, Ex)> = Vec::with_capacity(unknowns.len());
    for (&name, var) in unknowns.iter().zip(var_exs) {
        let Some((_, value)) = pairs.iter().find(|(p, _)| p == var) else {
            return Err(EngineError::Internal(format!(
                "solve: no value for the unknown {name}"
            )));
        };
        values.push((name, substitute_constants(value, &constants)));
    }
    let candidates: Vec<Vec<(&str, &Ex)>> =
        vec![values.iter().map(|(name, value)| (*name, value)).collect()];
    let checked = check_solutions(ctx, settings, &candidates, system);
    checked.answer(None, settings, holds_where, |_| {
        // The one candidate holds every value and stays whenever this runs — the note
        // intercepts the left-out case — so all the values are emitted.
        let entries = values
            .iter()
            .map(|(name, value)| Ok(presented_entry(name, clean_value(ctx, value)?)))
            .collect::<Result<Vec<_>, EngineError>>()?;
        Ok(EngineOutput {
            results: vec![vector(entries)],
            note: None,
            warning: None,
        })
    })
}

/// The arbitrary constant of each free unknown of a parametric linear solution: the symbol
/// `@1`, `@2`, … numbered in the order of the user's unknowns, as `(free, constant)` pairs
/// for [`substitute_constants`].
fn arbitrary_constants(ctx: &Context, var_exs: &[Ex], free: &[Ex]) -> Vec<(Ex, Ex)> {
    let mut constants = Vec::new();
    for (i, var) in var_exs.iter().enumerate() {
        if free.contains(var) {
            constants.push((var.clone(), ctx.symbol(&format!("@{}", i + 1))));
        }
    }
    constants
}

/// Replaces the left symbol of each pair by its right value: a parametric solution's free
/// unknowns by their arbitrary constants (see [`arbitrary_constants`]), or a condition's
/// unknowns by a candidate's values.
pub(crate) fn substitute_constants(value: &Ex, constants: &[(Ex, Ex)]) -> Ex {
    value.replace(|e| {
        constants
            .iter()
            .find(|(from, _)| e == from)
            .map(|(_, to)| to.clone())
    })
}

/// Cleans one linear solution value into its presented AST:
/// simplified, sign-normalised and cancelled (`ratsimp`, then the rational pass), then
/// summed over its one denominator when every term of the sum is a fraction with that
/// denominator — `k/3 + 1/3` prints `(k + 1)/3`. The arena distributes a rebuilt quotient
/// over the sum again, so the single fraction is built in our AST, where it stays.
fn clean_value(ctx: &Context, value: &Ex) -> Result<Expr, EngineError> {
    let simplified = value.simplify().ratsimp();
    let passed = rational::pass(ctx, &simplified);
    let (numer, denom) = passed.as_numer_denom();
    if denom == ctx.int(1) || !shares_one_denominator(&passed, &denom) {
        return Ok(present_value(from_ex(&passed)?));
    }
    Ok(present_value(div(from_ex(&numer)?, from_ex(&denom)?)))
}

/// Whether every top-level term of `ex` is a fraction with the denominator `denom`, so the
/// sum is one fraction (see [`clean_value`]). The arena interns equal structures, so equal
/// ids mean structurally equal denominators.
fn shares_one_denominator(ex: &Ex, denom: &Ex) -> bool {
    rational::top_level_terms(ex)
        .iter()
        .all(|term| term.as_numer_denom().1.id() == denom.id())
}

/// Pairs each unknown with its value in one solution, in order. symplex returns one
/// value per unknown; a mismatch is an engine inconsistency, so it is an internal error
/// rather than a silent truncation.
fn pair_solution<'a>(
    unknowns: &[&'a str],
    solution: &'a [Ex],
) -> Result<Vec<(&'a str, &'a Ex)>, EngineError> {
    if solution.len() != unknowns.len() {
        return Err(EngineError::Internal(format!(
            "solve: {} values for {} unknowns",
            solution.len(),
            unknowns.len()
        )));
    }
    Ok(unknowns
        .iter()
        .zip(solution)
        .map(|(&name, value)| (name, value))
        .collect())
}

/// The variable to solve for: the one name of `vars`, else the expression's only free
/// variable when `vars` is empty; anything else (several names, or none free) needs a choice.
pub(crate) fn unknown_of<'a>(expr: &'a Expr, vars: &'a [Name]) -> Result<&'a str, EngineError> {
    let choice = match vars {
        [name] => Some(name.as_str()),
        [] => single_var(&target_vars(expr, vars)),
        _ => None,
    };
    choice.ok_or_else(|| {
        EngineError::Unsupported(text!("msg-engine-choose-variable", "choose a variable"))
    })
}

/// One equation, as decided from its sides: an `Eq` relation `l = r` is solved as `l - r`, a
/// non-relation expression as `e = 0`. `≠` is refused; so is an inequality, which reaches
/// here only as an element of an equation-only system, a list holding one being solved by
/// [`super::inequality_system::solve_relations`] and a lone one by
/// [`super::inequality::solve_inequality`].
pub(crate) enum Equation<'a> {
    /// `l - r`.
    Sides(&'a Expr, &'a Expr),
    /// The expression itself, as `e = 0`.
    Whole(&'a Expr),
}

/// Decides one equation's sides (see [`Equation`]). `≠` is refused on its own; an inequality —
/// an element of an equation-only system here, a list holding one being routed to
/// [`super::inequality_system`] earlier, a lone one intercepted earlier still — is refused as
/// part of a system.
pub(crate) fn equation(item: &Expr) -> Result<Equation<'_>, EngineError> {
    match item {
        Expr::Node(head, children) if *head == Head::Eq => match children.as_slice() {
            [lhs, rhs] => Ok(Equation::Sides(lhs, rhs)),
            _ => Ok(Equation::Whole(item)),
        },
        Expr::Node(Head::Ne, _) => Err(ne_refusal()),
        Expr::Node(head, _) if head.is_relation() => Err(system_inequality_refusal()),
        _ => Ok(Equation::Whole(item)),
    }
}

/// Refuses an equation holding a list where a scalar is expected — one the matrix pass left
/// unevaluated: no symplex tree holds it, so the equation cannot be solved.
pub(crate) fn refuse_held_list(expr: &Expr) -> Result<(), EngineError> {
    if holds_list(expr) {
        return Err(EngineError::Unsupported(text!(
            "msg-engine-held-list",
            "the equation holds a vector or matrix that cannot be evaluated"
        )));
    }
    Ok(())
}

impl Equation<'_> {
    /// The equation as a symplex value in `ctx`: `l - r`, or the expression itself.
    pub(crate) fn to_ex(&self, ctx: &Context) -> Result<Ex, EngineError> {
        match self {
            Equation::Sides(lhs, rhs) => Ok(to_ex(ctx, lhs)? - to_ex(ctx, rhs)?),
            Equation::Whole(item) => to_ex(ctx, item),
        }
    }
}

/// The number of `abs` calls in `expr`.
fn abs_calls(expr: &Expr) -> usize {
    let Expr::Node(head, children) = expr else {
        return 0;
    };
    let own = matches!(head, Head::Fn(name) if name.as_str() == "abs");
    usize::from(own) + children.iter().map(abs_calls).sum::<usize>()
}

/// The roots of an equation with one absolute value that satisfy the equation, each tried in
/// `left - right`: a numeric root that leaves a non-zero number is extraneous (`abs(x) = x - 2`)
/// and dropped; a root that leaves anything else — a symbolic root such as `a + 1` of
/// `abs(x - 1) = a`, which fails for `a < 0` — cannot be told from a valid one, so `None`
/// asks for the echo instead of a possibly wrong answer.
fn checked_abs_roots(
    equation_ast: &Equation,
    unknown: &str,
    roots: Vec<Ex>,
    settings: &EvalSettings,
) -> Result<Option<Vec<Ex>>, EngineError> {
    let residual = match equation_ast {
        Equation::Sides(l, r) => add(vec![(*l).clone(), neg((*r).clone())]),
        Equation::Whole(e) => (*e).clone(),
    };
    let mut kept = Vec::new();
    for root in roots {
        let value = present(from_ex(&root)?);
        let at_root = acas_expr::substitute(&residual, &[(sym(unknown), value.clone())]);
        let (simplified, _) =
            super::simplify::simplify(&at_root, &SimplifyOptions::default(), settings)?;
        let left = super::simplify::numeric_value(&simplified);
        match left {
            Some(n) if n.numer().sign() == Sign::NoSign => kept.push(root),
            Some(_) if !has_free_variable(&value) => {}
            _ => return Ok(None),
        }
    }
    Ok(Some(kept))
}

/// One solution entry `name = value`, presented.
pub(crate) fn solution_entry(name: &str, value: &Ex) -> Result<Expr, EngineError> {
    Ok(presented_entry(name, present_value(from_ex(value)?)))
}

/// One solution entry `name = value` from an already presented value.
pub(crate) fn presented_entry(name: &str, value: Expr) -> Expr {
    eq(sym(name), value)
}

/// The echo of an unsolvable equation: the equation rearranged as one result entry, not an
/// error. A polynomial in the unknown echoes as (terms with the unknown) = −(the other
/// terms), in the unknown's descending powers (see [`polynomial_echo`]); anything else as
/// `left − right = 0` — `x = cos(x)` as `cos(x) - x = 0`, with a bare unknown on the left
/// moved to the right — and a bare expression as `e = 0`.
pub(crate) fn echo_entry(
    equation_ast: &Equation,
    equation_ex: &Ex,
    var: &Ex,
) -> Result<Expr, EngineError> {
    if let Some(echo) = polynomial_echo(equation_ex, var)? {
        return Ok(echo);
    }
    match equation_ast {
        Equation::Sides(l, r) => {
            let (l, r) = (*l, *r);
            let diff = if *r == int(0) {
                // A zero right side drops out: `e = 0` echoes as `e = 0`.
                l.clone()
            } else if matches!(l, Expr::Sym(_)) {
                // A bare unknown on the left moves to the right: `x = COS(x)` echoes
                // `COS(x) - x = 0`.
                add(vec![r.clone(), neg(l.clone())])
            } else {
                add(vec![l.clone(), neg(r.clone())])
            };
            Ok(eq(present(diff), int(0)))
        }
        Equation::Whole(e) => Ok(eq(present((*e).clone()), int(0))),
    }
}

/// The warning of what is shown back unsolved, so it does not read as an answer.
const UNSOLVED_WARNING: &str =
    "could not solve this; it is shown unsolved, which does not mean there are no solutions";

/// What Solve could not solve, shown back as the one result with [`UNSOLVED_WARNING`].
pub(crate) fn echo(expr: &Expr) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expr.clone()],
        note: None,
        warning: Some(Text::new("msg-engine-unsolved", UNSOLVED_WARNING)),
    })
}

/// The echo of an unsolvable equation as the only result, not an error (see [`echo_entry`]).
fn echo_response(equation_ast: &Equation, equation_ex: &Ex, var: &Ex) -> EngineResponse {
    echo(&echo_entry(equation_ast, equation_ex, var)?)
}

/// The polynomial echo of `equation_ex = 0` in `var` (see [`echo_entry`]): `Some` of the entry
/// "(terms with `var`) = −(the constant term)", the terms in `var`'s descending powers, when
/// `equation_ex` is a polynomial in `var` of degree at least 1; `None` when it is not. The
/// coefficients come from [`Ex::coeffs`], so `x^5 + p*x + q = 0` echoes as `x^5 + p*x = -q` and
/// `(x - a)*(x^5 + p*x + q) = 0` as `x^6 - a*x^5 + p*x^2 + (q - a*p)*x = a*q`.
fn polynomial_echo(equation_ex: &Ex, var: &Ex) -> Result<Option<Expr>, EngineError> {
    let Some(n) = equation_ex.degree(var) else {
        return Ok(None);
    };
    if n == 0 {
        return Ok(None);
    }
    let Some(coeffs) = equation_ex.coeffs(var) else {
        return Ok(None);
    };
    let ctx = var.context();
    let mut terms: Vec<Expr> = Vec::new();
    // Descending powers of the unknown; a zero coefficient (or one past the vector) drops out.
    for e in (1..=n).rev() {
        let Some(coeff) = coeffs.get(e) else {
            continue;
        };
        if coeff.is_zero_structural() {
            continue;
        }
        let power = present(from_ex(&var.pow(&ctx.int(e as i64)))?);
        let coeff = present(from_ex(coeff)?);
        let term = match coeff {
            // A coefficient of −1 negates the bare power, any other negated coefficient
            // negates the product.
            Expr::Node(Head::Neg, inner) => match inner.as_slice() {
                [only] if *only == int(1) => neg(power),
                [only] => neg(present(mul(vec![only.clone(), power]))),
                _ => mul(vec![Expr::Node(Head::Neg, inner), power]),
            },
            // A coefficient of one is the bare power.
            ref one if *one == int(1) => power,
            other => mul(vec![other, power]),
        };
        terms.push(term);
    }
    if terms.is_empty() {
        return Ok(None);
    }
    let zero = ctx.int(0);
    let constant = coeffs.first().unwrap_or(&zero);
    let right = present(from_ex(&(-constant.clone()))?);
    Ok(Some(eq(add(terms), right)))
}

/// Runs a symplex solve, mapping `NoSolution` to an empty list and any other error through
/// `refusal`.
fn or_no_solution<T>(
    solve: impl FnOnce() -> Result<Vec<T>, SymplexError>,
    refusal: impl FnOnce(SymplexError) -> EngineError,
) -> Result<Vec<T>, EngineError> {
    match solve() {
        Ok(values) => Ok(values),
        Err(e) if e.kind() == ErrorKind::NoSolution => Ok(Vec::new()),
        Err(e) => Err(refusal(e)),
    }
}

/// The note of an empty answer: no point satisfies the relations.
pub(crate) const NO_SOLUTIONS_NOTE: &str = "No solutions found";

/// [`NO_SOLUTIONS_NOTE`] as a text.
pub(crate) fn no_solutions_note() -> Text {
    Text::new("msg-engine-no-solutions", NO_SOLUTIONS_NOTE)
}

/// The empty result with the "No solutions found" note.
pub(crate) fn no_solutions() -> EngineResponse {
    Ok(EngineOutput {
        results: Vec::new(),
        note: Some(no_solutions_note()),
        warning: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use acas_expr::{parse_canonical, print_canonical};

    #[test]
    fn vector_equation_zips_equal_length_sides_in_order() {
        let lhs = vector(vec![sym("x"), sym("y")]);
        let rhs = vector(vec![int(1), int(2)]);
        let system = vector_equation(&lhs, &rhs).unwrap();
        assert_eq!(
            system,
            vector(vec![eq(sym("x"), int(1)), eq(sym("y"), int(2))])
        );
    }

    #[test]
    fn vector_equation_refuses_different_lengths() {
        let lhs = vector(vec![sym("x"), sym("y")]);
        let rhs = vector(vec![int(1)]);
        let err = vector_equation(&lhs, &rhs).unwrap_err();
        assert_eq!(
            err,
            EngineError::Unsupported(
                "vector equation sides have different lengths (2 vs 1)".into()
            )
        );
    }

    #[test]
    fn vector_equation_refuses_a_scalar_side() {
        let lhs = vector(vec![sym("x"), sym("y")]);
        for rhs in [&int(0), &sym("z")] {
            let err = vector_equation(&lhs, rhs).unwrap_err();
            assert_eq!(
                err,
                EngineError::Unsupported("cannot solve a vector equation against a scalar".into())
            );
        }
        let err = vector_equation(&int(0), &lhs).unwrap_err();
        assert_eq!(
            err,
            EngineError::Unsupported("cannot solve a vector equation against a scalar".into())
        );
    }

    #[test]
    fn run_solves_a_vector_equality_element_wise() {
        let expr = parse_canonical("[x^2 - 1, y - 2] = [0, 0]").unwrap();
        let vars = [Name::new("x"), Name::new("y")];
        let output = run(&expr, &expr, &vars, &EvalSettings::default()).unwrap();
        let texts: Vec<String> = output.results.iter().map(print_canonical).collect();
        assert_eq!(texts, ["[x = 1, y = 2]", "[x = -1, y = 2]"]);
    }

    #[test]
    fn run_refuses_a_vector_inequality() {
        let expr = parse_canonical("[x, y] /= [0, 0]").unwrap();
        let vars = [Name::new("x")];
        let err = run(&expr, &expr, &vars, &EvalSettings::default()).unwrap_err();
        assert_eq!(
            err,
            EngineError::Unsupported("solving ≠ is not available yet".into())
        );
    }

    #[test]
    fn pairs_equal_lengths_in_order() {
        let ctx = new_context();
        let unknowns = ["x", "y"];
        let solution = [ctx.int(1), ctx.int(2)];
        let pairs = pair_solution(&unknowns, &solution).unwrap();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].0, "x");
        assert_eq!(pairs[0].1, &ctx.int(1));
        assert_eq!(pairs[1].0, "y");
        assert_eq!(pairs[1].1, &ctx.int(2));
    }

    #[test]
    fn rejects_a_shorter_solution() {
        let ctx = new_context();
        let unknowns = ["x", "y", "z"];
        let solution = [ctx.int(1), ctx.int(2)];
        let err = pair_solution(&unknowns, &solution).unwrap_err();
        assert_eq!(
            err,
            EngineError::Internal("solve: 2 values for 3 unknowns".into())
        );
    }

    #[test]
    fn rejects_a_longer_solution() {
        let ctx = new_context();
        let unknowns = ["x", "y"];
        let solution = [ctx.int(1), ctx.int(2), ctx.int(3)];
        let err = pair_solution(&unknowns, &solution).unwrap_err();
        assert_eq!(
            err,
            EngineError::Internal("solve: 3 values for 2 unknowns".into())
        );
    }
}
