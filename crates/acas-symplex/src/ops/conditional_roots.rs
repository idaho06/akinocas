//! The roots of an equation that hold only for some values of its other letters. symplex's
//! `Ex::solve` refuses them and `Ex::solve_as_set` gives them with their conditions as a set;
//! this module reads that set structurally — never its printed text — when the plain solver
//! refuses the equation (see [`super::solve::solve_equation`]), and answers one
//! `unknown = piecewise(root, condition)` entry per root (see [`answer`]).

use std::collections::BTreeSet;

use acas_engine::{Assumption, EngineError, EngineOutput, EngineResponse, EvalSettings, VarDomain};
use acas_expr::build::func;
use acas_expr::names::{COMPLEX_PART_FUNCTIONS, PIECEWISE_FUNCTION};
use acas_expr::relation::is_condition;
use acas_expr::{Expr, Head, Name};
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
    Equation, SolveFindings, build_equation, echo_entry, echo_with, found_roots, presented_entry,
    readable, single_analysis, solution_entry,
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
/// gives has an accepted shape (see [`members`]), `None` when it does not, so the caller echoes
/// the equation instead; when declaring its letters positive would solve it (see
/// [`solved_with_positive`]), the echo carries the advice to declare signs. A condition that mentions the unknown means not solved, as does a root
/// that is not `readable`. A condition holding a call of `re`, `im` or `phase` cannot be read:
/// the equation echoes back with the advice to declare signs, or is not solved when every
/// letter it names has a declared sign (see [`unreadable_echo`]). Every other condition is
/// presented, tidied (see [`tidy`]) and decided by Check (see [`check::decide`]): proved true,
/// the root is plain; proved false, it is left out. The kept roots go through
/// [`declared_answer`], so the declared range of the unknown and the "holds only where"
/// warnings apply as they do to plain roots.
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
    let Some(members) = read_members(equation_ex, var, unknown, &ctx) else {
        let names = undeclared_letters([expr], unknown, settings);
        if !solved_with_positive(&names, expr, unknown, equation_ast, settings) {
            return Ok(None);
        }
        return signs_advice(&names, equation_ast, equation_ex, var).map(Some);
    };
    match unreadable_echo(&members, unknown, equation_ast, equation_ex, var, settings)? {
        Unreadable::None => {}
        Unreadable::Advise(response) => return Ok(Some(response)),
        Unreadable::Unsolved => return Ok(None),
    }
    let pairs = decide_conditions(members, settings);
    let values: Vec<Ex> = pairs.iter().map(|(root, _)| root.clone()).collect();
    let response = declared_answer(
        settings,
        unknown,
        values,
        None,
        expr,
        &mut findings.holds_where,
        |unknown, kept| kept_entries(&pairs, unknown, kept),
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

/// The members of the set `solve_as_set` gives for `equation_ex = 0` in `var`, when the set has
/// an accepted shape (see [`members`]), every root is `readable` and no condition mentions the
/// unknown; `None` otherwise, which means the equation is not solved.
fn read_members(equation_ex: &Ex, var: &Ex, unknown: &str, ctx: &Context) -> Option<Vec<Member>> {
    let set = equation_ex.solve_as_set(var);
    let found = members(&set.to_tree(), ctx)?;
    // A condition that mentions the unknown, or a root that cannot be written as input,
    // means the equation is not solved.
    for member in &found {
        if !readable(&member.roots) {
            return None;
        }
        if let Some(condition) = &member.condition
            && free_names(condition).contains(unknown)
        {
            return None;
        }
    }
    Some(found)
}

/// What the conditions that cannot be read decide for the answer.
enum Unreadable {
    /// No condition holds an unreadable call: the conditions are decided and the roots
    /// answered.
    None,
    /// A condition holds one and names a letter whose sign the request does not declare: the
    /// equation echoes with the advice to declare signs.
    Advise(EngineResponse),
    /// A condition holds one but every letter it names has a declared sign, so the advice
    /// would name no letter: the equation is not solved.
    Unsolved,
}

/// The echo for the conditions that cannot be read (see [`Unreadable`]): a condition holding a
/// call of `re`, `im` or `phase` cannot be read, so the equation echoes back with the advice to
/// declare signs, naming the letters the request declares no sign for.
fn unreadable_echo(
    members: &[Member],
    unknown: &str,
    equation_ast: &Equation<'_>,
    equation_ex: &Ex,
    var: &Ex,
    settings: &EvalSettings,
) -> Result<Unreadable, EngineError> {
    let unreadable: Vec<&Expr> = members
        .iter()
        .filter_map(|member| member.condition.as_ref())
        .filter(|condition| holds_complex_part_call(condition))
        .collect();
    if unreadable.is_empty() {
        return Ok(Unreadable::None);
    }
    let names = undeclared_letters(unreadable, unknown, settings);
    if names.is_empty() {
        return Ok(Unreadable::Unsolved);
    }
    signs_advice(&names, equation_ast, equation_ex, var).map(Unreadable::Advise)
}

/// The free letters of `exprs`, the unknown left out, that the request does not give a sign or a
/// range (see [`declares_sign`]), in alphabetical order.
fn undeclared_letters<'a>(
    exprs: impl IntoIterator<Item = &'a Expr>,
    unknown: &str,
    settings: &EvalSettings,
) -> Vec<&'a str> {
    let names: BTreeSet<&str> = exprs.into_iter().flat_map(free_names).collect();
    names
        .into_iter()
        .filter(|name| *name != unknown && !declares_sign(name, settings))
        .collect()
}

/// Whether the equation has roots once the letters `names` are declared positive. symplex
/// leaves some equations unsolved only because a sign is unknown (`x*ln(x) = a`), and its set
/// does not tell them from the ones it cannot solve at all.
fn solved_with_positive(
    names: &[&str],
    expr: &Expr,
    unknown: &str,
    equation_ast: &Equation<'_>,
    settings: &EvalSettings,
) -> bool {
    if names.is_empty() {
        return false;
    }
    let mut declared = settings.clone();
    declared
        .assumptions
        .retain(|assumption| !names.contains(&assumption.var.as_str()));
    declared
        .assumptions
        .extend(names.iter().map(|name| Assumption {
            var: Name::new(*name),
            domain: VarDomain::Positive,
        }));
    build_equation(expr, unknown, equation_ast, &declared)
        .and_then(|built| found_roots(&built.equation_ex, &built.var))
        .is_ok_and(|roots| roots.is_some_and(|roots| !roots.is_empty()))
}

/// The equation shown back with the advice to declare the signs of `names`.
fn signs_advice(
    names: &[&str],
    equation_ast: &Equation<'_>,
    equation_ex: &Ex,
    var: &Ex,
) -> Result<EngineResponse, EngineError> {
    let first = names.first().copied().unwrap_or_default().to_owned();
    let names = names.join(", ");
    let warning = text!(
        "msg-engine-depends-on-signs",
        "the solutions depend on the values of {names}; declaring their signs, such as {first} > 0, may solve this",
        names,
        first
    );
    let entry = echo_entry(equation_ast, equation_ex, var)?;
    Ok(echo_with(&entry, warning))
}

/// The roots with their conditions decided: each condition presented, tidied (see [`tidy`])
/// and decided by Check (see [`check::decide`]) — proved true, the roots are plain; proved
/// false, they are left out.
fn decide_conditions(members: Vec<Member>, settings: &EvalSettings) -> Vec<(Ex, Option<Expr>)> {
    let mut pairs: Vec<(Ex, Option<Expr>)> = Vec::new();
    for member in members {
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
                .into_iter()
                .map(|root| (root, condition.clone())),
        );
    }
    pairs
}

/// The result entries of the kept roots, each with its condition from `pairs`: one
/// `unknown = piecewise(root, condition)` entry per conditioned root, a plain
/// `unknown = root` entry per root whose condition was proved true. The kept roots are an
/// in-order subsequence of the values, so a cursor walks `pairs` in order; the association is
/// positional because two members can hold the same root under different conditions and
/// identical roots share one `Ex::id`.
fn kept_entries(pairs: &[(Ex, Option<Expr>)], unknown: &str, kept: &[Ex]) -> EngineResponse {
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
}

/// The members of the set `tree` gives, when its shape is accepted: one member or a union of
/// members (see [`member_of`]); `None` for any other shape, which means the equation is not
/// solved.
fn members(tree: &ExprTree, ctx: &Context) -> Option<Vec<Member>> {
    match tree {
        ExprTree::SetUnion { sets } => sets.iter().map(|set| member_of(set, ctx)).collect(),
        _ => member_of(tree, ctx).map(|member| vec![member]),
    }
}

/// One member of the set: a finite set, or an intersection of exactly one finite set with at
/// most one condition set (see [`intersection`]); `None` for any other shape.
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
    let mut elements: Option<&[ExprTree]> = None;
    let mut condition: Option<&ExprTree> = None;
    for set in sets {
        match set {
            ExprTree::FiniteSet { elements: found } if elements.is_none() => {
                elements = Some(found.as_slice());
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

/// Whether `expr` holds a call of `re`, `im` or `phase` — the complex-part functions
/// ([`COMPLEX_PART_FUNCTIONS`]) except `conj`, which reads as an ordinary call — which a user
/// cannot read in a condition.
fn holds_complex_part_call(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _)
            if name.as_str() != "conj" && COMPLEX_PART_FUNCTIONS.contains(&name.as_str()))
    })
}

/// Whether the request declares a sign or a range for `name`. Advice to declare it positive
/// would repeat or contradict that; `name >= 0` only leaves out the zero, so it does not count.
fn declares_sign(name: &str, settings: &EvalSettings) -> bool {
    settings.assumptions.iter().any(|assumption| {
        assumption.var.as_str() == name
            && !matches!(
                assumption.domain,
                VarDomain::Real | VarDomain::Complex | VarDomain::Integer | VarDomain::NonNegative
            )
    })
}
