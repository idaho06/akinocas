//! The one place every operation gets its symplex context.

use std::borrow::Cow;
use std::collections::BTreeSet;

use acas_engine::{AngleUnit, Domain, EngineError, EvalSettings, SimplifyOptions, VarDomain};
use acas_expr::Expr;
use acas_expr::Head;
use acas_expr::Name;
use acas_expr::build::{add, div, int, mul, sym};
use acas_expr::exact_number;
use acas_expr::free_variable_names;
use acas_expr::names::{ANGLE_FUNCTIONS, CONSTANTS, INVERSE_ANGLE_FUNCTIONS, is_angle_unit};
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::config::EvalConfig;
use symplex::context::Context;
use symplex::errors::SymplexError;
use symplex::expr::Ex;

use crate::{from_tree, ops, to_tree};

/// A fresh symplex context for one request.
///
/// symplex's caps on automatic numeric evaluation (`max_pow_exponent` 1000, `max_result_digits`
/// 5000) are lifted, so every integer result is exact (`1000!`, `2^1001`).
/// A runaway such as `9^9^9` is stopped by the worker's time limit and result cap instead.
/// The request's settings declare the variables in the context (see [`declare`]).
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

/// Declares every free variable of `expr` in `ctx`: each
/// distinct `Sym` name except the constants (`pi`, `e`, `i`, `inf`, `zoo`, `nan`) is declared
/// with the request's assumptions for it in order, or with the domain's default when it has
/// none. Assumptions on names absent from `expr` are ignored; contradictory assumptions are a
/// math error.
pub(crate) fn declare(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
) -> Result<(), EngineError> {
    declare_with(ctx, expr, settings, &[])
}

/// Like [`declare`], but every name in `complex` is declared complex, in either domain, instead
/// of with the request's assumptions for it (`x^3 = -8` gives its three roots in the real
/// domain too). A forced name that is not free in
/// `expr` is still declared.
pub(crate) fn declare_except(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
    complex: &[&str],
) -> Result<(), EngineError> {
    let forced = complex
        .iter()
        .map(|&name| (name, vec![Assumption::Complex]))
        .collect::<Vec<_>>();
    declare_with(ctx, expr, settings, &forced)
}

/// Like [`declare`], but `forced` is declared with `assumptions` instead of the request's
/// declarations for it — how a sign test declares one variable positive or negative while every
/// other name of `expr` keeps the request's declarations. A `forced` name absent from `expr` is
/// still declared.
pub(crate) fn declare_forced(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
    forced: &str,
    assumptions: &[Assumption],
) -> Result<(), EngineError> {
    declare_with(ctx, expr, settings, &[(forced, assumptions.to_vec())])
}

/// The shared body of [`declare`], [`declare_except`] and [`declare_forced`]: declares every
/// free name of `expr` in `ctx`, each with the assumptions its `forced` entry maps it to when it
/// has one, else with the request's assumptions for it (see [`assumptions_for`]); a `forced`
/// name absent from `expr` is still declared with its mapped assumptions.
fn declare_with(
    ctx: &Context,
    expr: &Expr,
    settings: &EvalSettings,
    forced: &[(&str, Vec<Assumption>)],
) -> Result<(), EngineError> {
    let free = all_names(expr);
    for name in &free {
        let assumptions = match forced.iter().find(|(entry, _)| entry == name) {
            Some((_, assumptions)) => assumptions.clone(),
            None => assumptions_for(name, settings),
        };
        ctx.symbol_with(name, &assumptions).map_err(math)?;
    }
    for (name, assumptions) in forced {
        if !free.contains(name) {
            ctx.symbol_with(name, assumptions).map_err(math)?;
        }
    }
    Ok(())
}

/// `expr` with its angles in radians when the angle unit is Degree — every angle function's
/// argument scaled by `pi/180` and every inverse angle function's value by `180/pi` (see
/// [`in_radians`]). With Radian the expression is borrowed unchanged.
pub(crate) fn to_radians<'a>(expr: &'a Expr, settings: &EvalSettings) -> Cow<'a, Expr> {
    match settings.angle_unit {
        AngleUnit::Radian => Cow::Borrowed(expr),
        AngleUnit::Degree => Cow::Owned(in_radians(expr)),
    }
}

/// Replaces every `deg`/`rad` leaf of `expr` by its value for the session angle unit (see
/// [`unit_value`]). An expression with no unit leaf is borrowed unchanged.
pub(crate) fn resolve_units<'a>(expr: &'a Expr, settings: &EvalSettings) -> Cow<'a, Expr> {
    if !contains_unit(expr) {
        return Cow::Borrowed(expr);
    }
    Cow::Owned(with_unit_values(expr, settings))
}

/// Whether `expr` has a `deg` or `rad` leaf anywhere.
fn contains_unit(expr: &Expr) -> bool {
    match expr {
        Expr::Sym(name) => is_angle_unit(name.as_str()),
        Expr::Node(_, children) => children.iter().any(contains_unit),
        _ => false,
    }
}

/// Rebuilds `expr` bottom-up with every angle unit leaf replaced by its value for the
/// session angle unit.
fn with_unit_values(expr: &Expr, settings: &EvalSettings) -> Expr {
    match expr {
        Expr::Sym(name) if is_angle_unit(name.as_str()) => {
            unit_value(name.as_str(), settings.angle_unit)
        }
        Expr::Node(head, children) => Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| with_unit_values(child, settings))
                .collect(),
        ),
        leaf => leaf.clone(),
    }
}

/// The value of the angle unit `name` for the angle mode: the mode's own unit is 1, the
/// other converts — `deg` is `pi/180` in radian mode, `rad` is `180/pi` in degree mode, so
/// nothing converts twice.
fn unit_value(name: &str, angle_unit: AngleUnit) -> Expr {
    match (name, angle_unit) {
        ("deg", AngleUnit::Radian) => deg_to_rad(),
        ("rad", AngleUnit::Degree) => rad_to_deg(),
        _ => int(1),
    }
}

/// Converts `expr` to a symplex value in `ctx`: the angles go to radians (see
/// [`to_radians`]), then the tree conversion (`to_tree`, `from_tree`).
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
    free_variable_names(expr)
        .into_iter()
        .map(Name::as_str)
        .collect()
}

/// Whether `expr` has a free variable ([`free_names`]: bound variables and a limit's direction
/// do not count), so `sum(k, k, 1, 3)` is a number.
pub(crate) fn has_free_variable(expr: &Expr) -> bool {
    acas_expr::has_free_variable(expr)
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

/// Whether the request declares `name` itself: one of its assumption entries is for `name`.
pub(crate) fn declared_in_request(name: &str, settings: &EvalSettings) -> bool {
    settings.assumptions.iter().any(|a| a.var.as_str() == name)
}

/// The symplex assumptions for `name`: the request's declarations for it in order, or the
/// domain's default when it has none. An integer parameter (`@n1`) with no declaration of its
/// own is always an integer, in either domain; an arbitrary constant (`@1`) keeps the domain
/// default. When any of its declarations gives the name a sign (a `Positive` or `Negative`
/// class from a bound), the plain `Real` entries of its other declarations are dropped: a
/// two-sided interval `b > 1, b < 3` declares `[Positive, Real]`, and the sign class is the one
/// `abs(b)` reads.
fn assumptions_for(name: &str, settings: &EvalSettings) -> Vec<Assumption> {
    let mut declared: Vec<Assumption> = settings
        .assumptions
        .iter()
        .filter(|a| a.var.as_str() == name)
        .flat_map(|a| var_domain(&a.domain))
        .collect();
    if declared
        .iter()
        .any(|a| matches!(a, Assumption::Positive | Assumption::Negative))
    {
        declared.retain(|a| !matches!(a, Assumption::Real));
    }
    if !declared.is_empty() {
        declared
    } else if acas_expr::names::is_integer_parameter(name) {
        vec![Assumption::Integer]
    } else {
        var_domain(&match settings.domain {
            Domain::Real => VarDomain::Real,
            Domain::Complex => VarDomain::Complex,
        })
    }
}

/// Maps one `VarDomain` to its symplex assumptions. symplex has no interval assumptions, so a
/// bound declaration keeps only the sign class its value implies (see [`bound_sign`]).
fn var_domain(domain: &VarDomain) -> Vec<Assumption> {
    match domain {
        VarDomain::Real => vec![Assumption::Real],
        VarDomain::Complex => vec![Assumption::Complex],
        VarDomain::Integer => vec![Assumption::Integer],
        VarDomain::Positive => vec![Assumption::Positive],
        VarDomain::Negative => vec![Assumption::Negative],
        VarDomain::NonNegative => vec![Assumption::Real, Assumption::NonNegative],
        VarDomain::NonPositive => vec![Assumption::Real, Assumption::NonPositive],
        VarDomain::Above { bound, .. } => bound_sign(bound, true),
        VarDomain::Below { bound, .. } => bound_sign(bound, false),
    }
}

/// The symplex assumptions of one bound declaration: the sign class the bound's value implies
/// — `Positive` for an `Above` bound above 0, `Negative` for a `Below` bound below 0, plain
/// `Real` when the bound is on the other side of 0. Open and closed ends give the same class
/// (a zero bound never reaches here: it reads as a sign domain).
fn bound_sign(bound: &Expr, above: bool) -> Vec<Assumption> {
    match exact_number(bound).map(|value| value.numer().sign()) {
        Some(Sign::Plus) if above => vec![Assumption::Positive],
        Some(Sign::Minus) if !above => vec![Assumption::Negative],
        _ => vec![Assumption::Real],
    }
}

// ---------------------------------------------------------------- angle conversion

/// Rebuilds `expr` bottom-up with every angle in radians: the argument `a` of every `sin`,
/// `cos`, `tan`, `cot`, `sec`, `csc` becomes `a*pi/180` — term by term when `a` is a sum,
/// the shape symplex expands (`sin(x*pi/180 + y*pi/180)`, not `sin((x + y)*pi/180)`) — and
/// the value of every `asin`, `acos`, `atan`, `acot`, `asec`, `acsc` becomes that value times
/// `180/pi`, with its own argument converted too.
pub(crate) fn in_radians(expr: &Expr) -> Expr {
    match expr {
        Expr::Node(Head::Fn(name), children) if ANGLE_FUNCTIONS.contains(&name.as_str()) => {
            let children: Vec<Expr> = children.iter().map(in_radians).collect();
            let children = match children.as_slice() {
                [Expr::Node(Head::Add, terms)] => vec![add(terms
                    .iter()
                    .map(|term| mul(vec![term.clone(), deg_to_rad()]))
                    .collect())],
                [a] => vec![mul(vec![a.clone(), deg_to_rad()])],
                _ => children,
            };
            Expr::Node(Head::Fn(name.clone()), children)
        }
        Expr::Node(Head::Fn(name), children)
            if INVERSE_ANGLE_FUNCTIONS.contains(&name.as_str()) =>
        {
            mul(vec![
                Expr::Node(
                    Head::Fn(name.clone()),
                    children.iter().map(in_radians).collect(),
                ),
                rad_to_deg(),
            ])
        }
        Expr::Node(head, children) => {
            Expr::Node(head.clone(), children.iter().map(in_radians).collect())
        }
        leaf => leaf.clone(),
    }
}

/// The session settings with the angle unit set to Radian: what an operation runs with
/// inside the degree-mode bracket (see [`crate::engine`]), so no inner pass converts
/// anything.
pub(crate) fn radian_settings(settings: &EvalSettings) -> EvalSettings {
    EvalSettings {
        angle_unit: AngleUnit::Radian,
        ..settings.clone()
    }
}

/// `expr`, whose angles are in radians, rebuilt with every angle in degrees, working from
/// the outside in: the argument `a` of every `sin`, `cos`, `tan`, `cot`, `sec`, `csc`
/// becomes `a*180/pi`, simplified while it is still in radians (see [`tidy`]) and then
/// converted inside, and the value of every `asin`, `acos`, `atan`, `acot`, `asec`, `acsc`
/// becomes that value times `pi/180`. A product, quotient or negation that holds an inverse
/// function is scaled and simplified as a whole, so `180*asin(x)/pi` comes back as `asin(x)`.
/// A tidying that fails or gives other than one result keeps the unsimplified expression,
/// which has the same value.
pub(crate) fn to_degrees(expr: &Expr, radian: &EvalSettings) -> Expr {
    match expr {
        Expr::Node(Head::Fn(name), children) if ANGLE_FUNCTIONS.contains(&name.as_str()) => {
            let children = children
                .iter()
                .map(|a| {
                    let scaled = mul(vec![a.clone(), rad_to_deg()]);
                    to_degrees(&tidy(scaled, radian), radian)
                })
                .collect();
            Expr::Node(Head::Fn(name.clone()), children)
        }
        // A term holding an inverse function: its pi/180 factor cancels against the 180/pi
        // the request conversion put on the value, so the whole term is simplified as one.
        Expr::Node(Head::Mul | Head::Div | Head::Neg, _) if has_inverse_angle(expr) => {
            tidy(inverse_scaled(expr, radian), radian)
        }
        Expr::Node(Head::Fn(name), _) if INVERSE_ANGLE_FUNCTIONS.contains(&name.as_str()) => {
            inverse_scaled(expr, radian)
        }
        Expr::Node(head, children) => Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| to_degrees(child, radian))
                .collect(),
        ),
        leaf => leaf.clone(),
    }
}

/// `expr` — an inverse angle call, or a product, quotient or negation on the way to one —
/// with every inverse value scaled by `pi/180` (its argument converted, see [`to_degrees`])
/// and every other part converted: readied for [`tidy`] to cancel the scale against the
/// `180/pi` the request conversion put on the value.
fn inverse_scaled(expr: &Expr, radian: &EvalSettings) -> Expr {
    match expr {
        Expr::Node(Head::Fn(name), children)
            if INVERSE_ANGLE_FUNCTIONS.contains(&name.as_str()) =>
        {
            mul(vec![
                Expr::Node(
                    Head::Fn(name.clone()),
                    children
                        .iter()
                        .map(|child| to_degrees(child, radian))
                        .collect(),
                ),
                deg_to_rad(),
            ])
        }
        Expr::Node(head @ (Head::Mul | Head::Div | Head::Neg), children) => Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| inverse_scaled(child, radian))
                .collect(),
        ),
        other => to_degrees(other, radian),
    }
}

/// Whether `expr` holds an inverse angle function call anywhere.
fn has_inverse_angle(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), children) => {
            INVERSE_ANGLE_FUNCTIONS.contains(&name.as_str())
                || children.iter().any(has_inverse_angle)
        }
        Expr::Node(_, children) => children.iter().any(has_inverse_angle),
        _ => false,
    }
}

/// `expr` simplified with the default options under `radian` settings, kept as it is when
/// the simplification fails or gives other than one result — the same value either way.
fn tidy(expr: Expr, radian: &EvalSettings) -> Expr {
    match ops::simplify::run(&expr, &SimplifyOptions::default(), radian) {
        Ok(output) => match output.results.as_slice() {
            [one] => one.clone(),
            _ => expr,
        },
        Err(_) => expr,
    }
}

/// The degrees-to-radians factor as an expression: `pi/180`.
fn deg_to_rad() -> Expr {
    div(sym("pi"), int(180))
}

/// The radians-to-degrees factor as an expression: `180/pi`.
fn rad_to_deg() -> Expr {
    div(int(180), sym("pi"))
}
