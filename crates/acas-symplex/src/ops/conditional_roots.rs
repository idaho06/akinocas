//! The roots of an equation that hold only for some values of its other letters. symplex's
//! `Ex::solve` refuses them and `Ex::solve_as_set` gives them with their conditions as a set;
//! this module reads that set structurally — never its printed text — and answers one
//! `unknown = piecewise(root, condition)` entry per root, a root whose condition the
//! declarations settle staying plain and one proved false left out (see [`answer`]). A set
//! whose shape is not a finite set or a union of them — each at most intersected with one
//! condition set and the reals — means the equation is not solved, and so does a condition
//! that mentions the unknown; a condition holding a call of `re`, `im` or `phase` cannot be
//! read, and the equation echoes back with the advice to declare signs instead of the usual
//! unsolved warning.

use acas_engine::{EngineError, EngineOutput, EngineResponse, EvalSettings, VarDomain};
use acas_expr::build::func;
use acas_expr::names::PIECEWISE_FUNCTION;
use acas_expr::relation::is_condition;
use acas_expr::{Expr, Head};
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::tree::ExprTree;

use crate::context::{free_names, from_ex};
use crate::from_tree::from_tree;
use crate::present::present;

use super::check::{self, Verdict};
use super::declared::declared_answer;
use super::log_constants::present_value;
use super::solve::{
    Equation, SolveFindings, echo_entry, presented_entry, readable, single_analysis, solution_entry,
};
use super::tidy_conditions::tidy;

/// One member of the solution set: its roots and the condition they hold under, `None` when
/// they hold unconditionally.
struct Member {
    /// The roots, as symplex values of the equation's context.
    roots: Vec<Ex>,
    /// The condition the roots hold under, converted from the set's tree.
    condition: Option<Expr>,
}

/// The conditional roots of `equation_ex = 0` in `var`, answered like the plain roots are
/// (see [`super::solve::solve_equation`]): `Some` of the response when the set `solve_as_set`
/// gives has an accepted shape, `None` when it does not, so the caller echoes the equation
/// instead. An accepted shape is one member or a union of members, each a finite set or
/// an intersection of exactly one finite set with at most one condition set — the reals in
/// the intersection add nothing and are ignored. A condition that mentions the unknown means
/// not solved, as does a root that is not `readable`. A condition holding a call of `re`,
/// `im` or `phase` cannot be read: the equation echoes back with the warning that names the
/// letters whose signs to declare. Every other condition is presented, tidied (see
/// [`tidy`]) and decided by Check (see [`check::decide`]): proved true, the root is plain;
/// proved false, it is left out. The kept roots go through [`declared_answer`], so the
/// declared range of the unknown and the "holds only where" warnings apply as they do to
/// plain roots.
pub(crate) fn answer(
    equation_ex: &Ex,
    var: &Ex,
    unknown: &str,
    equation_ast: &Equation<'_>,
    expr: &Expr,
    settings: &EvalSettings,
    findings: &mut SolveFindings,
) -> Result<Option<EngineResponse>, EngineError> {
    let ctx = var.context();
    let set = equation_ex.solve_as_set(var);
    let Some(members) = members(&set.to_tree(), &ctx) else {
        return Ok(None);
    };
    // A condition that mentions the unknown, or a root that cannot be written as input,
    // means the equation is not solved.
    for member in &members {
        if !readable(&member.roots) {
            return Ok(None);
        }
        if let Some(condition) = &member.condition
            && free_names(condition).contains(unknown)
        {
            return Ok(None);
        }
    }
    // A condition holding a call of `re`, `im` or `phase` cannot be read: echo the equation
    // with the advice to declare signs, naming the letters the request does not declare
    // positive or negative; with none, the usual echo warning stands (see [`answer`]).
    let unreadable: Vec<&Expr> = members
        .iter()
        .filter_map(|member| member.condition.as_ref())
        .filter(|condition| holds_complex_part_call(condition))
        .collect();
    if !unreadable.is_empty() {
        let mut names: Vec<&str> = unreadable
            .iter()
            .flat_map(|condition| free_names(condition))
            .filter(|name| !declares_sign(name, settings))
            .collect();
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            return Ok(None);
        }
        let first = names[0].to_owned();
        let names = names.join(", ");
        let warning = text!(
            "msg-engine-depends-on-signs",
            "the solutions depend on the values of {names}; declaring their signs, such as {first} > 0, may solve this",
            names,
            first
        );
        let entry = echo_entry(equation_ast, equation_ex, var)?;
        return Ok(Some(Ok(EngineOutput {
            results: vec![entry],
            note: None,
            warning: Some(warning),
        })));
    }
    // Each condition presented, tidied and decided: proved true, the roots are plain;
    // proved false, they are left out.
    let mut pairs: Vec<(Ex, Option<Expr>)> = Vec::new();
    for member in &members {
        let condition = match &member.condition {
            None => None,
            Some(condition) => {
                let tidied = tidy(&present(condition.clone()), settings);
                match check::decide(&tidied, settings) {
                    Ok(Verdict::True) => None,
                    Ok(Verdict::False) => continue,
                    _ => Some(tidied),
                }
            }
        };
        pairs.extend(
            member
                .roots
                .iter()
                .map(|root| (root.clone(), condition.clone())),
        );
    }
    let values: Vec<Ex> = pairs.iter().map(|(root, _)| root.clone()).collect();
    let response = declared_answer(
        settings,
        unknown,
        values,
        None,
        expr,
        &mut findings.holds_where,
        |unknown, kept| {
            // The kept roots are an in-order subsequence of the values, so a cursor walks
            // the pairs to each kept root's condition.
            let mut cursor = 0;
            let mut results = Vec::with_capacity(kept.len());
            for value in kept {
                while cursor < pairs.len() && pairs[cursor].0.id() != value.id() {
                    cursor += 1;
                }
                let Some((_, condition)) = pairs.get(cursor) else {
                    return Err(EngineError::Internal(
                        "solve: a kept root lost its condition".into(),
                    ));
                };
                cursor += 1;
                results.push(match condition {
                    Some(condition) => presented_entry(
                        unknown,
                        func(
                            PIECEWISE_FUNCTION,
                            vec![present_value(from_ex(value)?), condition.clone()],
                        ),
                    ),
                    None => solution_entry(unknown, value)?,
                });
            }
            Ok(EngineOutput {
                results,
                note: None,
                warning: None,
            })
        },
    );
    // Hand the built equation to the special-values analysis, as the plain path does (see
    // [`super::solve::solve_equation`]).
    findings.system = Some(single_analysis(
        expr,
        unknown,
        ctx,
        equation_ex.clone(),
        var.clone(),
    ));
    Ok(Some(response))
}

/// The members of the set `tree` gives, when its shape is accepted (see [`answer`]); `None`
/// for any other shape, which means the equation is not solved.
fn members(tree: &ExprTree, ctx: &Context) -> Option<Vec<Member>> {
    match tree {
        ExprTree::FiniteSet { elements } => Some(vec![member(elements, None, ctx)]),
        ExprTree::SetUnion { sets } => sets.iter().map(|set| member_of(set, ctx)).collect(),
        ExprTree::SetIntersection { sets } => Some(vec![intersection(sets, ctx)?]),
        _ => None,
    }
}

/// One member of a union: a finite set, or an intersection of exactly one finite set with at
/// most one condition set (see [`intersection`]).
fn member_of(tree: &ExprTree, ctx: &Context) -> Option<Member> {
    match tree {
        ExprTree::FiniteSet { elements } => Some(member(elements, None, ctx)),
        ExprTree::SetIntersection { sets } => intersection(sets, ctx),
        _ => None,
    }
}

/// The member of an intersection: exactly one finite set and at most one condition set; the
/// reals (`-oo` to `oo`) add nothing and are ignored. Any other part — a second finite set, a
/// second condition set, any other interval or set — means the shape is not accepted.
fn intersection(sets: &[ExprTree], ctx: &Context) -> Option<Member> {
    let mut elements: Option<&Vec<ExprTree>> = None;
    let mut condition: Option<&ExprTree> = None;
    for set in sets {
        match set {
            ExprTree::FiniteSet { elements: found } if elements.is_none() => {
                elements = Some(found);
            }
            ExprTree::ConditionSet {
                condition: found, ..
            } if condition.is_none() => {
                condition = Some(found);
            }
            ExprTree::Interval { start, end, .. }
                if matches!(start.as_ref(), ExprTree::NegInfinity)
                    && matches!(end.as_ref(), ExprTree::Infinity) => {}
            _ => return None,
        }
    }
    let condition = match condition {
        Some(tree) => Some(from_tree(tree).ok().filter(is_condition)?),
        None => None,
    };
    Some(member(elements?, condition, ctx))
}

/// One member from its finite-set elements and its converted condition.
fn member(elements: &[ExprTree], condition: Option<Expr>, ctx: &Context) -> Member {
    Member {
        roots: elements
            .iter()
            .map(|element| ctx.from_tree(element))
            .collect(),
        condition,
    }
}

/// Whether `expr` holds a call of `re`, `im` or `phase` — symplex's Re, Im and Arg — which a
/// user cannot read in a condition.
fn holds_complex_part_call(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _) if matches!(name.as_str(), "re" | "im" | "phase"))
    })
}

/// Whether the request declares `name` positive or negative.
fn declares_sign(name: &str, settings: &EvalSettings) -> bool {
    settings.assumptions.iter().any(|assumption| {
        assumption.var.as_str() == name
            && matches!(assumption.domain, VarDomain::Positive | VarDomain::Negative)
    })
}
