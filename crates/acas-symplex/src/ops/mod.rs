//! One module per engine operation. [`crate::engine`] dispatches a request
//! to its operation's `run` (Check excepted: the engine builds the output from
//! [`check::decide`]'s verdict); `calculus`, `matrix` and `integers` are passes of Simplify's walk,
//! [`conditions`] holds the conditions under which an equation is real and defined, and [`declared`]
//! checks solve's solutions against them and the request's declarations — none of them an
//! operation of its own. `lists` and [`iterates`] evaluate the command-valued forms
//! (the list generators, `solve`, `factor`, `expand`, `maximize` and `minimize`) before an
//! operation maps over an expression; `commands` holds `solve` with `factor` and `expand`, and
//! [`optimize`] holds `maximize` and `minimize`. [`piecewise`] holds the
//! guards against handing symplex what it cannot hold — a `piecewise` condition with an
//! undefined side, a list where a scalar is expected. [`diff_piecewise`] checks a derivative
//! at the points where a `piecewise` in the body changes cases and patches the branchwise
//! answer. [`special_values`] reads the matrix calls
//! whose answer is the one for general parameter values and works out the warning that names
//! the values to check. [`student_warnings`] works out the warnings for an answer a reader may
//! not expect: a result unbounded or undefined, a pole inside a definite integral's interval,
//! and a principal root where a real one exists. [`tidy_conditions`] rewrites the conditions
//! of the piecewise calls in an answer symplex returned, in one place before presentation, so
//! a region reads the way a person writes it and a declaration that settles it shows.
//! [`conditional_roots`] reads the roots that hold only for some values of an equation's other
//! letters out of the set `solve_as_set` gives, when the plain solver refuses the equation.
//! [`inequality`] solves a lone inequality and shares its set computation with
//! [`inequality_system`], which solves a system of relations —
//! in one unknown piece by piece, in several unknowns with the corner points of the region
//! (see [`region`]), over the exact linear constraints of [`linear`], which [`optimize`]
//! optimizes over too. [`shorter_forms`] holds the passes that trade a form for a shorter equal
//! one: the optional Simplify passes, an `asin`/`acos` of a constant against a matching `atan` and
//! `sign(u)` against `abs(u)` of the same real `u`, and the presented form of the roots of an
//! equation.

pub(crate) mod angle_scale;
pub(crate) mod approximate;
pub(crate) mod bessel;
pub(crate) mod calculus;
pub(crate) mod check;
pub(crate) mod commands;
pub(crate) mod complex;
pub(crate) mod complex_args;
pub(crate) mod conditional_roots;
pub(crate) mod conditions;
pub(crate) mod declared;
pub(crate) mod diff_piecewise;
pub(crate) mod divergence;
pub(crate) mod exp_kernel;
pub(crate) mod expand;
pub(crate) mod factor;
pub(crate) mod families;
pub(crate) mod identity;
pub(crate) mod inequality;
pub(crate) mod inequality_system;
pub(crate) mod integers;
pub(crate) mod iterates;
pub(crate) mod linear;
pub(crate) mod lists;
pub(crate) mod log_constants;
pub(crate) mod matrix;
pub(crate) mod optimize;
pub(crate) mod piecewise;
pub(crate) mod poly_roots;
pub(crate) mod rational;
pub(crate) mod region;
pub(crate) mod shorter_forms;
pub(crate) mod simplify;
pub(crate) mod solve;
pub(crate) mod solve_general;
pub(crate) mod special_values;
pub(crate) mod student_warnings;
pub(crate) mod tidy_conditions;
pub(crate) mod trig;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::{Expr, Head, Name};
use acas_i18n::Text;

/// `expr` with the value of every node the engine's tree cannot hold, children first: the matrix
/// pass on each node and, with `calculus`, the calculus pass before it, each collecting its
/// warnings there. Scalar parts keep their form: nothing is simplified, since cancelling a
/// factor changes the solutions of an equation. A sum/product whose body holds a generic matrix
/// call over the index is decided before the walk descends into the body, which would evaluate
/// the call once for general index values (see [`calculus::index_call`]). `bound` names the
/// variables whose values the operation is not to speak of, such as the unknowns of a solve.
pub(crate) fn evaluate_operands(
    expr: &Expr,
    bound: &[Name],
    settings: &EvalSettings,
    mut calculus: Option<&mut Vec<Text>>,
) -> Result<Expr, EngineError> {
    fn go(
        expr: &Expr,
        bound: &[Name],
        settings: &EvalSettings,
        calculus: &mut Option<&mut Vec<Text>>,
    ) -> Result<Expr, EngineError> {
        if let Some(decided) = calculus::index_call(expr, settings) {
            return decide(expr, decided, bound, settings, calculus);
        }
        let Expr::Node(head, children) = expr else {
            return Ok(expr.clone());
        };
        let inside = calculus::bound_inside(expr, bound);
        let children = children
            .iter()
            .map(|child| go(child, &inside, settings, calculus))
            .collect::<Result<Vec<_>, _>>()?;
        let walked = Expr::Node(head.clone(), children);
        let mut unused = Vec::new();
        let warnings = calculus.as_deref_mut().unwrap_or(&mut unused);
        match calculus::waiting_binder(expr, &walked, settings, warnings)? {
            Some(decided) => decide(expr, decided, bound, settings, calculus),
            None => passes(walked, bound, settings, calculus),
        }
    }

    fn decide(
        expr: &Expr,
        decided: calculus::IndexCall,
        bound: &[Name],
        settings: &EvalSettings,
        calculus: &mut Option<&mut Vec<Text>>,
    ) -> Result<Expr, EngineError> {
        match decided.combine(|term| go(term, bound, settings, calculus))? {
            Some(combined) => passes(combined, bound, settings, calculus),
            None => Ok(expr.clone()),
        }
    }

    fn passes(
        node: Expr,
        bound: &[Name],
        settings: &EvalSettings,
        calculus: &mut Option<&mut Vec<Text>>,
    ) -> Result<Expr, EngineError> {
        // A leaf keeps its form: the passes run on nodes only.
        let Expr::Node(..) = &node else {
            return Ok(node);
        };
        let node = match calculus.as_deref_mut() {
            Some(warnings) => calculus::eval(node, bound, settings, warnings)?,
            None => node,
        };
        // The matrix pass collects its warnings where the calculus pass collects its own;
        // with no channel (the matrix-only operand pass) they are dropped. The operand pass
        // serves operations that show their results, so a result too long to read keeps the
        // call as typed (see [`matrix::TooLong`]).
        let mut unused = Vec::new();
        let warnings = calculus.as_deref_mut().unwrap_or(&mut unused);
        matrix::eval(node, settings, warnings, matrix::TooLong::KeepCall)
    }

    go(expr, bound, settings, &mut calculus)
}

/// The paired entries of two vectors of one length, or the paired cells, row by row, of two
/// matrices of one shape; `None` for any other pair of expressions.
pub(crate) fn same_shape_cells<'a>(
    lhs: &'a Expr,
    rhs: &'a Expr,
) -> Option<Vec<(&'a Expr, &'a Expr)>> {
    match (lhs, rhs) {
        (Expr::Node(Head::Vector, l), Expr::Node(Head::Vector, r)) if l.len() == r.len() => {
            Some(l.iter().zip(r).collect())
        }
        (Expr::Node(Head::Matrix, l), Expr::Node(Head::Matrix, r)) if l.len() == r.len() => l
            .iter()
            .zip(r)
            .map(|(lrow, rrow)| same_shape_cells(lrow, rrow))
            .collect::<Option<Vec<_>>>()
            .map(|rows| rows.concat()),
        _ => None,
    }
}

/// The verdict of an `And`/`Or` condition from its parts' verdicts, `None` undecided: an `And`
/// is `Some(false)` as soon as one part is false and `Some(true)` when all are true; an `Or` is
/// `Some(true)` as soon as one part is true and `Some(false)` when all are false. A part left
/// undecided leaves the condition undecided unless another part already decides it.
pub(crate) fn combine_verdicts(
    head: &Head,
    verdicts: impl Iterator<Item = Option<bool>>,
) -> Option<bool> {
    // The verdict one part alone decides the condition with: false for an `And`, true for an `Or`.
    let short_circuit = matches!(head, Head::Or);
    let mut undecided = false;
    for verdict in verdicts {
        match verdict {
            Some(value) if value == short_circuit => return Some(value),
            Some(_) => {}
            None => undecided = true,
        }
    }
    (!undecided).then_some(!short_circuit)
}

/// Applies `f` side by side wherever a relation sits, so no relation collapses to
/// True/False and every one keeps the head the user typed: both sides of a binary
/// relation and the three parts of a chained relation are mapped, and the children of an
/// `And`/`Or`, the entries of a vector and the rows of a matrix are mapped recursively by
/// this same structural map, so a relation inside a condition, a vector or a matrix is split
/// into its sides exactly like one at the top level. Any other expression goes to `f` whole.
pub(crate) fn per_side(
    expr: &Expr,
    f: impl Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    map_per_side(expr, &f)
}

/// The recursive worker of [`per_side`], with `f` as a trait object so the recursion does not
/// add a `&` layer to a generic parameter at every level.
fn map_per_side(
    expr: &Expr,
    f: &dyn Fn(&Expr) -> Result<Expr, EngineError>,
) -> Result<Expr, EngineError> {
    // A relation keeps the head the user typed and maps over its parts: the two sides of a
    // binary relation, the three parts of a chained one.
    if let Expr::Node(head, children) = expr
        && (head.is_relation() && children.len() == 2
            || matches!(head, Head::Chain(_)) && children.len() == 3)
    {
        let children = children
            .iter()
            .map(|part| whole(part, f))
            .collect::<Result<Vec<_>, EngineError>>()?;
        return Ok(Expr::Node(head.clone(), children));
    }
    if let Expr::Node(head @ (Head::And | Head::Or | Head::Vector | Head::Matrix), children) = expr
    {
        let children = children
            .iter()
            .map(|child| map_per_side(child, f))
            .collect::<Result<Vec<_>, EngineError>>()?;
        return Ok(Expr::Node(head.clone(), children));
    }
    whole(expr, f)
}

/// Applies `f` to `expr` whole — unless `expr` holds the empty list `[]` somewhere below it:
/// `[]` is a value no symplex conversion can hold (a matrix needs at least one entry, a tree
/// has no vector at all), so such an expression keeps its head and is mapped child by child
/// instead, which maps over the `[]` itself and leaves it unchanged.
fn whole(expr: &Expr, f: &dyn Fn(&Expr) -> Result<Expr, EngineError>) -> Result<Expr, EngineError> {
    if !contains_empty_list(expr) {
        return f(expr);
    }
    let Expr::Node(head, children) = expr else {
        return f(expr);
    };
    let children = children
        .iter()
        .map(|child| map_per_side(child, f))
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(Expr::Node(head.clone(), children))
}

/// Whether `expr` holds the empty list `[]` — a `Vector` node with no children — anywhere.
pub(crate) fn contains_empty_list(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Node(Head::Vector, children) if children.is_empty()))
}
