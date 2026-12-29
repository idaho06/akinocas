//! The differentiability check of a derivative at the points where a `piecewise` in the
//! differentiated body changes cases. The branchwise derivative symplex gives ignores what
//! happens at a breakpoint; this module decides the derivative there by the one-sided limits
//! of the difference quotient of the whole body and patches the answer with a case list in
//! front, superseding any point case of the branchwise answer a patch case replaces.

use std::collections::BTreeSet;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{func, sym};
use acas_expr::names::PIECEWISE_FUNCTION;
use acas_expr::{Expr, Head, has_free_variable, print_canonical, substitute};
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;
use symplex::tree::ExprTree;

use crate::context::{all_names, declared_context, from_ex, math, to_ex};
use crate::present::{contains_sym, is_special_constant};

/// The warning for a condition mentioning the variable whose breakpoints cannot be found.
pub(crate) const BREAKPOINTS_UNCHECKED: &str =
    "differentiability at the breakpoints is not checked";

/// The warning for a breakpoint whose differentiability cannot be decided: the variable name
/// and the point in canonical text.
fn undecided_warning(var: &str, point: &Expr) -> String {
    format!(
        "differentiability at {var} = {} is not checked",
        print_canonical(point)
    )
}

/// Whether `expr` holds a `piecewise` call with a condition mentioning `name`.
pub(crate) fn holds_piecewise_mentioning(expr: &Expr, name: &str) -> bool {
    expr.any(|node| match node {
        Expr::Node(Head::Fn(func), args) if func.as_str() == PIECEWISE_FUNCTION => args
            .iter()
            .skip(1)
            .step_by(2)
            .any(|condition| contains_sym(condition, name)),
        _ => false,
    })
}

/// The breakpoints of the `piecewise` calls in `body` whose conditions mention `var`: the
/// points where the two sides of such a condition are equal. `Ok(None)` when a condition
/// mentioning `var` has breakpoints that cannot be found.
pub(crate) fn collect_breakpoints(
    body: &Expr,
    var: &str,
    settings: &EvalSettings,
) -> Result<Option<Vec<Expr>>, EngineError> {
    let mut points = Vec::new();
    let mut undecided = false;
    collect_into(body, var, settings, &mut points, &mut undecided)?;
    if undecided {
        return Ok(None);
    }
    let mut unique: Vec<Expr> = Vec::with_capacity(points.len());
    for point in points {
        if !unique.contains(&point) {
            unique.push(point);
        }
    }
    Ok(Some(unique))
}

/// The walk of [`collect_breakpoints`]: every `piecewise` call contributes the breakpoints of
/// its conditions mentioning `var`, and its values are walked for nested calls.
fn collect_into(
    expr: &Expr,
    var: &str,
    settings: &EvalSettings,
    points: &mut Vec<Expr>,
    undecided: &mut bool,
) -> Result<(), EngineError> {
    match expr {
        Expr::Node(head, args) if super::piecewise::is_piecewise_head(head) => {
            for condition in args.iter().skip(1).step_by(2) {
                if !contains_sym(condition, var) {
                    continue;
                }
                match condition_breakpoints(condition, var, settings)? {
                    Some(mut found) => points.append(&mut found),
                    None => *undecided = true,
                }
            }
            for value in args.iter().step_by(2) {
                collect_into(value, var, settings, points, undecided)?;
            }
        }
        Expr::Node(_, children) => {
            for child in children {
                collect_into(child, var, settings, points, undecided)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The points where the two sides of `condition` are equal, solved for `var`; `None` when
/// they cannot be found. A condition that is not a binary relation gives no points, and one
/// whose sides are never equal gives none either. A difference periodic in `var` equalizes
/// at points repeating without end, and solving returns only the principal ones, so its
/// breakpoints count as not findable.
fn condition_breakpoints(
    condition: &Expr,
    var: &str,
    settings: &EvalSettings,
) -> Result<Option<Vec<Expr>>, EngineError> {
    let Expr::Node(head, sides) = condition else {
        return Ok(Some(vec![]));
    };
    if !head.is_relation() || sides.len() != 2 {
        return Ok(Some(vec![]));
    }
    let ctx = declared_context(condition, settings)?;
    let var_ex = ctx.symbol(var);
    let lhs = to_ex(&ctx, &sides[0])?;
    let rhs = to_ex(&ctx, &sides[1])?;
    let difference = &lhs - &rhs;
    if super::solve::periodic_kind(&difference.simplify(), var, false).is_some() {
        return Ok(None);
    }
    match difference.solve(&var_ex) {
        Ok(solutions) => {
            let mut points = Vec::with_capacity(solutions.len());
            for solution in &solutions {
                // A point known to be non-real is no breakpoint of a function on the real
                // line.
                if solution.is_real() == Some(false) {
                    continue;
                }
                points.push(from_ex(solution)?);
            }
            Ok(Some(points))
        }
        // No real solution: the sides are never equal, so the condition does not change
        // truth value and gives no breakpoint.
        Err(SymplexError::NoSolution { .. }) => Ok(Some(vec![])),
        Err(_) => Ok(None),
    }
}

/// The verdict of the differentiability check at one breakpoint.
enum Verdict {
    /// The derivative exists and equals this value.
    Value(Ex),
    /// The derivative does not exist: the body has no finite value at the point, or the
    /// one-sided limits differ or one is infinite.
    Nan,
    /// The check cannot be decided.
    Undecided,
}

/// The one-sided limits of the difference quotient `(f(x) - f(c)) / (x - c)` of `body_ex` at
/// `point_ex`, with `f(c)` the body at the point. A body whose value at the point is infinite
/// or undefined (`inf`, `zoo`, `nan`) has no difference quotient there, so the verdict is
/// `nan` without taking limits. At a symbolic point the quotient is taken in the shift
/// `x = c + t` — `shift` is the fresh real symbol `t` and its name — and the limits at
/// `t = 0`: a `piecewise` condition then compares numbers against numbers, which the direct
/// limit at a symbolic point misdecides. A limit holding a free symbol depends on a
/// parameter, so the check is undecided unless the two limits are the same expression; a
/// limit holding a `piecewise` or the shift symbol itself is never a value.
fn check_at(body_ex: &Ex, var_ex: &Ex, point_ex: &Ex, shift: Option<(&Ex, &str)>) -> Verdict {
    let at_point = body_ex.subs(var_ex, point_ex).simplify();
    if is_special_value(&at_point) {
        return Verdict::Nan;
    }
    let (quotient, limit_var, limit_point) = match shift {
        Some((t_ex, _)) => {
            let shifted = body_ex.subs(var_ex, &(point_ex + t_ex));
            (
                (&shifted - &at_point) / t_ex,
                t_ex,
                body_ex.context().int(0),
            )
        }
        None => (
            (body_ex - &at_point) / (var_ex - point_ex),
            var_ex,
            point_ex.clone(),
        ),
    };
    let (Ok(left), Ok(right)) = (
        quotient.try_limit_left(limit_var, &limit_point),
        quotient.try_limit_right(limit_var, &limit_point),
    ) else {
        return Verdict::Undecided;
    };
    let (Ok(left_expr), Ok(right_expr)) = (from_ex(&left), from_ex(&right)) else {
        return Verdict::Undecided;
    };
    // A limit that itself holds a `piecewise` is no value: which case applies there is
    // undecided.
    if holds_piecewise(&left_expr) || holds_piecewise(&right_expr) {
        return Verdict::Undecided;
    }
    if let Some((_, name)) = shift
        && (contains_sym(&left_expr, name) || contains_sym(&right_expr, name))
    {
        // The limit keeps the shift symbol, so the point is not decided.
        return Verdict::Undecided;
    }
    if has_free_variable(&left_expr) || has_free_variable(&right_expr) {
        // A parameter in a limit makes its finiteness and the equality of the two sides
        // depend on the parameter's value; only identical limits are equal for all values.
        if left_expr == right_expr && is_finite_value(&left) {
            return Verdict::Value(left);
        }
        return Verdict::Undecided;
    }
    if !is_finite_value(&left) || !is_finite_value(&right) {
        return Verdict::Nan;
    }
    let difference = (&left - &right).simplify();
    match difference.is_zero() {
        Some(true) => Verdict::Value(left),
        Some(false) => Verdict::Nan,
        None => Verdict::Undecided,
    }
}

/// Whether `ex` converts to an expression holding an infinite or undefined constant — `inf`,
/// `zoo` or `nan` — so the body has no finite value at the point.
fn is_special_value(ex: &Ex) -> bool {
    from_ex(ex).is_ok_and(|expr| expr.any(is_special_constant))
}

/// Whether `expr` holds a `piecewise` call anywhere.
fn holds_piecewise(expr: &Expr) -> bool {
    expr.any(
        |node| matches!(node, Expr::Node(head, _) if super::piecewise::is_piecewise_head(head)),
    )
}

/// Whether `ex` is a finite value: `inf`, `zoo` and `nan` are not.
fn is_finite_value(ex: &Ex) -> bool {
    from_ex(ex).is_ok_and(|expr| !expr.any(is_special_constant))
}

/// Whether `condition` is the point case `var = point` (in either side order).
fn is_point_case(condition: &Expr, var: &str, point: &Expr) -> bool {
    let Expr::Node(Head::Eq, sides) = condition else {
        return false;
    };
    let [lhs, rhs] = sides.as_slice() else {
        return false;
    };
    (matches!(lhs, Expr::Sym(name) if name.as_str() == var) && rhs == point)
        || (matches!(rhs, Expr::Sym(name) if name.as_str() == var) && lhs == point)
}

/// Patches the branchwise derivative `branchwise` of `body` in `var` at the breakpoints of
/// the `piecewise` calls in `body`. At each breakpoint the one-sided limits of the difference
/// quotient of the whole body decide the derivative there: equal finite limits give the
/// value (a case is added only when the branchwise answer does not already give it), differing
/// or infinite limits give `nan`, and an undecided check keeps the branchwise answer and
/// pushes a warning. A breakpoint where the body has no finite value gives `nan` as well,
/// unless no case of a `piecewise` without else holds there — the body has no value at the
/// point, so the branchwise answer has none either, and no case and no warning are added.
/// The patch cases go in front of the branchwise answer, superseding any point case of theirs
/// they replace.
pub(crate) fn patch_derivative(
    body: &Expr,
    var: &str,
    branchwise: &Expr,
    settings: &EvalSettings,
    warnings: &mut Vec<String>,
) -> Result<Expr, EngineError> {
    if !holds_piecewise_mentioning(body, var) {
        return Ok(branchwise.clone());
    }
    let Some(points) = collect_breakpoints(body, var, settings)? else {
        warnings.push(BREAKPOINTS_UNCHECKED.to_owned());
        return Ok(branchwise.clone());
    };
    if points.is_empty() {
        return Ok(branchwise.clone());
    }
    let ctx = declared_context(body, settings)?;
    let var_ex = ctx.symbol(var);
    let body_ex = to_ex(&ctx, body)?;
    let branchwise_ex = to_ex(&ctx, branchwise)?;

    // The shift symbol for the symbolic points: x = point + t puts the point at 0, where the
    // one-sided limits decide a piecewise condition between numbers.
    let shift = if points.iter().any(has_free_variable) {
        Some(fresh_shift(&ctx, body, branchwise, &points, var)?)
    } else {
        None
    };

    let mut patch_cases: Vec<(Expr, Expr)> = Vec::new();
    for point in &points {
        let point_ex = to_ex(&ctx, point)?;
        let point_shift = match &shift {
            Some((t_ex, name)) if has_free_variable(point) => Some((t_ex, name.as_str())),
            _ => None,
        };
        match check_at(&body_ex, &var_ex, &point_ex, point_shift) {
            Verdict::Value(value_ex) => {
                // A case is added only when the branchwise answer does not already give
                // this value at the point, so a smooth joint keeps its branches.
                let at_point = branchwise_ex.subs(&var_ex, &point_ex).simplify();
                let agrees = (&at_point - &value_ex).simplify().is_zero() == Some(true);
                if !agrees {
                    patch_cases.push((from_ex(&value_ex)?, point.clone()));
                }
            }
            Verdict::Nan => {
                // No case holds at the point: the body has no value there, so the branchwise
                // answer has none either — no case and no warning are due.
                if !no_case_holds(body, var, point, &ctx) {
                    patch_cases.push((sym("nan"), point.clone()));
                }
            }
            Verdict::Undecided => warnings.push(undecided_warning(var, point)),
        }
    }

    if patch_cases.is_empty() {
        return Ok(branchwise.clone());
    }
    Ok(build_patched(branchwise, var, &patch_cases))
}

/// A fresh real symbol for the shift `x = point + t`, with its name: a name no expression in
/// play uses, so the shift captures no variable of the body, the answer or the points.
fn fresh_shift(
    ctx: &Context,
    body: &Expr,
    branchwise: &Expr,
    points: &[Expr],
    var: &str,
) -> Result<(Ex, String), EngineError> {
    let mut used: BTreeSet<&str> = all_names(body);
    used.extend(all_names(branchwise));
    for point in points {
        used.extend(all_names(point));
    }
    used.insert(var);
    let mut index = 0;
    loop {
        let name = if index == 0 {
            "t".to_owned()
        } else {
            format!("t{index}")
        };
        if !used.contains(name.as_str()) {
            let ex = ctx.symbol_with(&name, &[Assumption::Real]).map_err(math)?;
            return Ok((ex, name));
        }
        index += 1;
    }
}

/// Whether some `piecewise` call in `body` has no else value and no case holding at `point` —
/// every condition decides false there — so the body has no value at the point.
fn no_case_holds(body: &Expr, var: &str, point: &Expr, ctx: &Context) -> bool {
    body.any(|node| {
        let Expr::Node(head, args) = node else {
            return false;
        };
        // An else value holds at every point, so only a call without one can have no case.
        if !super::piecewise::is_piecewise_head(head) || args.is_empty() || args.len() % 2 == 1 {
            return false;
        }
        args.iter()
            .skip(1)
            .step_by(2)
            .all(|condition| condition_false_at(condition, var, point, ctx))
    })
}

/// Whether `condition` with `var` replaced by `point` decides false. A condition that stays
/// undecided — a parameter it still holds, a side that does not convert — counts as not
/// false, so only a certainly valueless point qualifies.
fn condition_false_at(condition: &Expr, var: &str, point: &Expr, ctx: &Context) -> bool {
    let substituted = substitute(condition, &[(sym(var), point.clone())]);
    to_ex(ctx, &substituted).is_ok_and(|ex| ex.simplify().to_tree() == ExprTree::BoolFalse)
}

/// The patched answer: the patch cases in front of the branchwise derivative, with any point
/// case of the branchwise derivative a patch case supersedes removed.
fn build_patched(branchwise: &Expr, var: &str, patch_cases: &[(Expr, Expr)]) -> Expr {
    let (cases, else_value) = match branchwise {
        Expr::Node(head, args) if super::piecewise::is_piecewise_head(head) => {
            let (pairs, remainder) = args.as_chunks::<2>();
            let cases: Vec<(Expr, Expr)> = pairs
                .iter()
                .map(|pair| (pair[0].clone(), pair[1].clone()))
                .collect();
            let else_value = match remainder {
                [value] => value.clone(),
                // No else value: the branchwise answer stays whole behind the patch.
                _ => return prepend_cases(patch_cases, var, branchwise.clone()),
            };
            (cases, else_value)
        }
        _ => (Vec::new(), branchwise.clone()),
    };
    let kept: Vec<(Expr, Expr)> = cases
        .into_iter()
        .filter(|(_, condition)| {
            !patch_cases
                .iter()
                .any(|(_, point)| is_point_case(condition, var, point))
        })
        .collect();
    let remaining = if kept.is_empty() {
        else_value
    } else {
        let mut args = Vec::with_capacity(kept.len() * 2 + 1);
        for (value, condition) in kept {
            args.push(value);
            args.push(condition);
        }
        args.push(else_value);
        func(PIECEWISE_FUNCTION, args)
    };
    prepend_cases(patch_cases, var, remaining)
}

/// `piecewise(value₁, var = point₁, …, remaining)`: the patch cases in front of `remaining`.
fn prepend_cases(patch_cases: &[(Expr, Expr)], var: &str, remaining: Expr) -> Expr {
    let mut args = Vec::with_capacity(patch_cases.len() * 2 + 1);
    for (value, point) in patch_cases {
        args.push(value.clone());
        args.push(Expr::Node(Head::Eq, vec![sym(var), point.clone()]));
    }
    args.push(remaining);
    func(PIECEWISE_FUNCTION, args)
}
