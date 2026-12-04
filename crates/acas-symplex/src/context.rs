//! The one place every operation gets its symplex context (implementation-plan P4.5).

use std::collections::BTreeSet;

use acas_engine::{AngleUnit, Domain, EngineError, EvalSettings, VarDomain};
use acas_expr::Expr;
use acas_expr::Head;
use acas_expr::build::{div, int, mul, sym};
use symplex::assumptions::Assumption;
use symplex::config::EvalConfig;
use symplex::context::Context;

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

/// The names `to_tree` turns into constants, never variables.
const CONSTANTS: [&str; 4] = ["pi", "e", "i", "inf"];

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
    for name in free_names(expr) {
        let assumptions = assumptions_for(&name, settings);
        ctx.symbol_with(&name, &assumptions)
            .map_err(|e| EngineError::Math(e.to_string()))?;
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

/// The distinct names of every `Sym` leaf in `expr`, except the constants.
fn free_names(expr: &Expr) -> BTreeSet<String> {
    fn collect(expr: &Expr, names: &mut BTreeSet<String>) {
        match expr {
            Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) => {
                names.insert(name.as_str().to_owned());
            }
            Expr::Node(_, children) => children.iter().for_each(|c| collect(c, names)),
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
        let default = match settings.domain {
            Domain::Real => VarDomain::Real,
            Domain::Complex => VarDomain::Complex,
        };
        var_domain(default)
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
            match children.as_slice() {
                [a] => Expr::Node(
                    Head::Fn(name.clone()),
                    vec![mul(vec![a.clone(), div(sym("pi"), int(180))])],
                ),
                _ => Expr::Node(Head::Fn(name.clone()), children),
            }
        }
        Expr::Node(head, children) => {
            Expr::Node(head.clone(), children.iter().map(in_radians).collect())
        }
        leaf => leaf.clone(),
    }
}
