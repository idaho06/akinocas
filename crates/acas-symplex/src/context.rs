//! The one place every operation gets its symplex context (implementation-plan P4.5).

use std::borrow::Cow;
use std::collections::BTreeSet;

use acas_engine::{AngleUnit, Domain, EngineError, EvalSettings, VarDomain};
use acas_expr::Expr;
use acas_expr::Head;
use acas_expr::Name;
use acas_expr::build::{div, int, mul, sym};
use acas_expr::free_variables;
use acas_expr::names::CONSTANTS;
use symplex::assumptions::Assumption;
use symplex::config::EvalConfig;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;

use crate::{from_tree, to_tree};

/// A fresh symplex context for one request.
///
/// symplex's caps on automatic numeric evaluation (`max_pow_exponent` 1000, `max_result_digits`
/// 5000) are lifted, so every integer result is exact, as in Derive (`1000!`, `2^1001`; see
/// `.docs/research/phase4-probes.md`). A runaway such as `9^9^9` is stopped by the worker's time
/// limit and result cap instead (ADR 0021 §5). The request's settings declare the variables in
/// the context (P4.8, see [`declare`]).
pub(crate) fn new_context() -> Context {
    Context::with_config(EvalConfig {
        max_pow_exponent: usize::MAX,
        max_result_digits: usize::MAX,
        ..EvalConfig::default()
    })
}

/// A fresh symplex context with `expr`'s free variables declared (see [`declare`]): the
/// shared start of an operation that converts `expr` (see [`to_ex`]).
pub(crate) fn declared_context(
    expr: &Expr,
    settings: &EvalSettings,
) -> Result<Context, EngineError> {
    let ctx = new_context();
    declare(&ctx, expr, settings)?;
    Ok(ctx)
}

/// A symplex value converted back to our AST, raw (no presentation): [`from_tree`] of its
/// tree.
pub(crate) fn from_ex(ex: &Ex) -> Result<Expr, EngineError> {
    Ok(from_tree(&ex.to_tree())?)
}

/// A symplex error as an engine math error.
pub(crate) fn math(e: SymplexError) -> EngineError {
    EngineError::Math(e.to_string())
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
    let free = all_names(expr);
    for name in &free {
        let assumptions = if complex.contains(name) {
            vec![Assumption::Complex]
        } else {
            assumptions_for(name, settings)
        };
        ctx.symbol_with(name, &assumptions).map_err(math)?;
    }
    for name in complex {
        if !free.contains(name) {
            ctx.symbol_with(name, &[Assumption::Complex])
                .map_err(math)?;
        }
    }
    Ok(())
}

/// Converts trig arguments from degrees to radians when the angle unit is Degree
/// (implementation-plan P4.8; Proposed, unverified against Derive): the argument `a` of every
/// `sin`, `cos`, `tan`, `cot`, `sec`, `csc` becomes `a*pi/180`. With Radian the expression is
/// borrowed unchanged.
pub(crate) fn to_radians<'a>(expr: &'a Expr, settings: &EvalSettings) -> Cow<'a, Expr> {
    match settings.angle_unit {
        AngleUnit::Radian => Cow::Borrowed(expr),
        AngleUnit::Degree => Cow::Owned(in_radians(expr)),
    }
}

/// Converts `expr` to a symplex value in `ctx` (implementation-plan P4.8): the trig arguments go
/// to radians (see [`to_radians`]), then the tree conversion (`to_tree`, `from_tree`).
pub(crate) fn to_ex(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
) -> Result<Ex, EngineError> {
    let radians = to_radians(expr, settings);
    let tree = to_tree(&radians)?;
    Ok(ctx.from_tree(&tree))
}

/// The distinct names of every `Sym` leaf in `expr`, except the constants — bound variables
/// included: the names the declaration pass declares.
pub(crate) fn all_names(expr: &Expr) -> BTreeSet<&str> {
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

/// The free variables of `expr` ([`free_variables`]: bound variables and a limit's direction
/// left out) — the "all variables" of an operation's empty `vars`, and the variables a Check
/// note names.
pub(crate) fn free_names(expr: &Expr) -> BTreeSet<&str> {
    let free = free_variables(expr);
    all_names(expr)
        .into_iter()
        .filter(|name| free.iter().any(|f| f.as_str() == *name))
        .collect()
}

/// Whether `expr` has a free `Sym` leaf — any symbol but the constants — stopping at the first
/// one, without allocating the set of [`free_names`].
pub(crate) fn has_free_variable(expr: &Expr) -> bool {
    fn has(expr: &Expr) -> bool {
        match expr {
            Expr::Sym(name) if !CONSTANTS.contains(&name.as_str()) => true,
            Expr::Node(_, children) => children.iter().any(has),
            _ => false,
        }
    }
    has(expr)
}

/// The variables an operation targets: the given `vars` when there are any, else the free names
/// of `expr` (see [`free_names`]).
pub(crate) fn target_vars<'a>(expr: &'a Expr, vars: &'a [Name]) -> BTreeSet<&'a str> {
    if vars.is_empty() {
        free_names(expr)
    } else {
        vars.iter().map(Name::as_str).collect()
    }
}

/// The one variable of `vars`, when there is exactly one.
pub(crate) fn single_var<'a>(vars: &BTreeSet<&'a str>) -> Option<&'a str> {
    if vars.len() == 1 {
        vars.iter().next().copied()
    } else {
        None
    }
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
