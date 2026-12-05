//! The one place every operation gets its symplex context (implementation-plan P4.5).

use std::collections::BTreeSet;

use acas_engine::{AngleUnit, Domain, EngineError, EvalSettings, VarDomain};
use acas_expr::Expr;
use acas_expr::Head;
use acas_expr::build::{div, int, mul, sym};
use acas_expr::names::CONSTANTS;
use symplex::assumptions::Assumption;
use symplex::config::EvalConfig;
use symplex::context::Context;
use symplex::expr::Ex;

use crate::to_tree;

/// A fresh symplex context for one request.
///
/// symplex's caps on automatic numeric evaluation (`max_pow_exponent` 1000, `max_result_digits`
/// 5000) are lifted, so every integer result is exact, as in Derive (`1000!`, `2^1001`; see
/// `.docs/research/phase4-probes.md`). A runaway such as `9^9^9` is stopped by the worker's time
/// limit and result cap instead (ADR 0021 §5). The settings declare variables in P4.8.
pub(crate) fn new_context(_settings: &EvalSettings) -> Context {
    Context::with_config(EvalConfig {
        max_pow_exponent: usize::MAX,
        max_result_digits: usize::MAX,
        ..EvalConfig::default()
    })
}

/// The functions whose single argument is an angle.
const ANGLE_FNS: [&str; 6] = ["sin", "cos", "tan", "cot", "sec", "csc"];

/// Declares every free variable of `expr` in `ctx` (implementation-plan P4.8; S6 §2): each
/// distinct `Sym` name except the constants `pi`, `e`, `i`, `inf` is declared with the request's
/// assumptions for it in order, or with the domain's default when it has none. Assumptions on
/// names absent from `expr` are ignored; contradictory assumptions are a math error.
pub(crate) fn declare(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
) -> Result<(), EngineError> {
    declare_except(ctx, expr, settings, &[])
}

/// Like [`declare`], but every name in `complex` is declared complex, in either domain, instead
/// of with the request's assumptions for it (Solve's unknown, derive-reference §2b check 4:
/// `x^3 = -8` gives its three roots in the real domain too). A forced name that is not free in
/// `expr` is still declared.
pub(crate) fn declare_except(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
    complex: &[&str],
) -> Result<(), EngineError> {
    let free = free_names(expr);
    for name in &free {
        let assumptions = if complex.contains(name) {
            vec![Assumption::Complex]
        } else {
            assumptions_for(name, settings)
        };
        ctx.symbol_with(name, &assumptions)
            .map_err(|e| EngineError::Math(e.to_string()))?;
    }
    for name in complex {
        if !free.contains(name) {
            ctx.symbol_with(name, &[Assumption::Complex])
                .map_err(|e| EngineError::Math(e.to_string()))?;
        }
    }
    Ok(())
}

/// Converts trig arguments from degrees to radians when the angle unit is Degree
/// (implementation-plan P4.8; Proposed, unverified against Derive): the argument `a` of every
/// `sin`, `cos`, `tan`, `cot`, `sec`, `csc` becomes `a*pi/180`. With Radian the expression is
/// returned unchanged.
pub(crate) fn to_radians(expr: &Expr, settings: &EvalSettings) -> Expr {
    match settings.angle_unit {
        AngleUnit::Radian => expr.clone(),
        AngleUnit::Degree => in_radians(expr),
    }
}

/// Converts `expr` to a symplex value in `ctx` (implementation-plan P4.8): the trig arguments go
/// to radians (see [`to_radians`]), then the tree conversion (`to_tree`, `from_tree`).
pub(crate) fn to_ex(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
) -> Result<Ex, EngineError> {
    let tree = to_tree(&to_radians(expr, settings))?;
    Ok(ctx.from_tree(&tree))
}

/// The distinct names of every `Sym` leaf in `expr`, except the constants — the free variables
/// the declaration pass declares, and the "all variables" of an operation's empty `vars`.
pub(crate) fn free_names(expr: &Expr) -> BTreeSet<&str> {
    fn collect<'a>(expr: &'a Expr, names: &mut BTreeSet<&'a str>) {
        match expr {
            Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) => {
                names.insert(name.as_str());
            }
            Expr::Node(_, children) => {
                for child in children {
                    collect(child, names);
                }
            }
            _ => {}
        }
    }
    let mut names = BTreeSet::new();
    collect(expr, &mut names);
    names
}

/// The symplex assumptions for `name`: the request's declarations for it in order, or the
/// domain's default when it has none.
fn assumptions_for(name: &str, settings: &EvalSettings) -> Vec<Assumption> {
    let declared: Vec<Assumption> = settings
        .assumptions
        .iter()
        .filter(|a| a.var.as_str() == name)
        .flat_map(|a| var_domain(a.domain))
        .collect();
    if declared.is_empty() {
        var_domain(match settings.domain {
            Domain::Real => VarDomain::Real,
            Domain::Complex => VarDomain::Complex,
        })
    } else {
        declared
    }
}

/// Maps one `VarDomain` to its symplex assumptions.
fn var_domain(domain: VarDomain) -> Vec<Assumption> {
    match domain {
        VarDomain::Real => vec![Assumption::Real],
        VarDomain::Complex => vec![Assumption::Complex],
        VarDomain::Integer => vec![Assumption::Integer],
        VarDomain::Positive => vec![Assumption::Positive],
        VarDomain::Negative => vec![Assumption::Negative],
        VarDomain::NonNegative => vec![Assumption::Real, Assumption::NonNegative],
        VarDomain::NonPositive => vec![Assumption::Real, Assumption::NonPositive],
    }
}

/// Rebuilds `expr` bottom-up with every angle argument in radians.
fn in_radians(expr: &Expr) -> Expr {
    match expr {
        Expr::Node(Head::Fn(name), children) if ANGLE_FNS.contains(&name.as_str()) => {
            let children: Vec<Expr> = children.iter().map(in_radians).collect();
            let children = match children.as_slice() {
                [a] => vec![mul(vec![a.clone(), div(sym("pi"), int(180))])],
                _ => children,
            };
            Expr::Node(Head::Fn(name.clone()), children)
        }
        Expr::Node(head, children) => {
            Expr::Node(head.clone(), children.iter().map(in_radians).collect())
        }
        leaf => leaf.clone(),
    }
}
