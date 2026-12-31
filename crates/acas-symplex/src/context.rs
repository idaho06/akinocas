//! The one place every operation gets its symplex context.

use std::borrow::Cow;
use std::collections::BTreeSet;

use acas_engine::{AngleUnit, Domain, EngineError, EvalSettings, VarDomain};
use acas_expr::Expr;
use acas_expr::Head;
use acas_expr::Name;
use acas_expr::build::{add, div, int, mul, sym};
use acas_expr::exact_number;
use acas_expr::free_variable_names;
use acas_expr::names::{ANGLE_FUNCTIONS, CONSTANTS, INVERSE_ANGLE_FUNCTIONS, is_angle_unit};
use acas_expr::substitute;
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::config::EvalConfig;
use symplex::context::Context;
use symplex::errors::{ErrorKind, SymplexError};
use symplex::expr::Ex;

use crate::present::contains_sym;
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

/// A symplex error as an engine error, mapped by its [`ErrorKind`]: the user reads what
/// happened in AkinoCAS's words, not symplex's internals. An internal error keeps symplex's
/// own text, for the log; a divergence reads "this diverges" unless the caller keeps the
/// integral's own text (see [`crate::ops::approximate`]).
pub(crate) fn math(e: SymplexError) -> EngineError {
    match e.kind() {
        ErrorKind::Unsupported => EngineError::Unsupported(text!(
            "msg-engine-no-method",
            "there is no method for this yet"
        )),
        ErrorKind::BudgetExhausted | ErrorKind::SizeLimit | ErrorKind::Overflow => {
            EngineError::TooLarge(text!(
                "msg-engine-grows-too-large",
                "the computation grows too large"
            ))
        }
        ErrorKind::PrecisionExhausted | ErrorKind::Underflow => EngineError::Math(text!(
            "msg-engine-digits-unreachable",
            "the digits asked for cannot be reached"
        )),
        ErrorKind::ContradictoryAssumptions => match e.symbol() {
            Some(name) => EngineError::Math(text!(
                "msg-engine-declarations-contradict",
                "the declarations of {name} contradict each other",
                name
            )),
            None => EngineError::Math(text!("msg-engine-no-answer", "no answer was found")),
        },
        ErrorKind::Divergent => {
            EngineError::Math(text!("msg-engine-this-diverges", "this diverges"))
        }
        ErrorKind::FreeSymbol => match e.symbol() {
            Some(name) => EngineError::Math(text!(
                "msg-engine-free-symbol",
                "there is no numeric value while {name} is free",
                name
            )),
            None => EngineError::Math(text!("msg-engine-no-answer", "no answer was found")),
        },
        ErrorKind::Singular => {
            EngineError::Math(text!("msg-engine-singular", "the matrix is singular"))
        }
        ErrorKind::NotDiagonalizable => EngineError::Math(text!(
            "msg-engine-not-diagonalizable",
            "the matrix is not diagonalizable"
        )),
        ErrorKind::NoSolution => {
            EngineError::Math(text!("msg-engine-no-solution", "there is no solution"))
        }
        ErrorKind::Infinite => {
            EngineError::Math(text!("msg-engine-infinite-value", "the value is infinite"))
        }
        ErrorKind::Undetermined | ErrorKind::NotConverged => {
            EngineError::Math(text!("msg-engine-no-answer", "no answer was found"))
        }
        ErrorKind::Internal => EngineError::Internal(e.to_string()),
        _ => EngineError::Math(text!("msg-engine-no-answer", "no answer was found")),
    }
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
/// [`in_radians`]), with no variable rescaled. With Radian the expression is borrowed unchanged.
pub(crate) fn to_radians<'a>(expr: &'a Expr, settings: &EvalSettings) -> Cow<'a, Expr> {
    match settings.angle_unit {
        AngleUnit::Radian => Cow::Borrowed(expr),
        AngleUnit::Degree => Cow::Owned(in_radians(expr, &BTreeSet::new())),
    }
}

/// Replaces every `deg`/`rad` leaf of `expr` by its value for the session angle unit (see
/// [`unit_value`]). An expression with no unit leaf is borrowed unchanged.
pub(crate) fn resolve_units<'a>(expr: &'a Expr, settings: &EvalSettings) -> Cow<'a, Expr> {
    if !expr.any(|node| matches!(node, Expr::Sym(name) if is_angle_unit(name.as_str()))) {
        return Cow::Borrowed(expr);
    }
    Cow::Owned(with_unit_values(expr, settings))
}

/// Rebuilds `expr` bottom-up with every angle unit leaf replaced by its value for the
/// session angle unit.
fn with_unit_values(expr: &Expr, settings: &EvalSettings) -> Expr {
    expr.map_bottom_up(|node| match node {
        Expr::Sym(name) if is_angle_unit(name.as_str()) => {
            unit_value(name.as_str(), settings.angle_unit)
        }
        other => other,
    })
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

/// Converts `expr` to a symplex value in `ctx`: the tree conversion (`to_tree`, then
/// `ctx.from_tree`). The angles are already in radians — the degree-mode boundary converts
/// every expression before the operation runs (see [`crate::engine`]), and the paths that skip
/// the boundary convert their subterms themselves (see [`to_radians`]).
pub(crate) fn to_ex(ctx: &Context, expr: &Expr) -> Result<Ex, EngineError> {
    let tree = to_tree(expr)?;
    Ok(ctx.from_tree(&tree))
}

/// Converts `expr` to a symplex value in `ctx`, with `indices` the enclosing sum/product
/// indices whose binders have numeric limits (see [`crate::to_tree::to_tree_in`]): a `comb`
/// call whose only free variables are these stays unknown to symplex.
pub(crate) fn to_ex_in(ctx: &Context, expr: &Expr, indices: &[&str]) -> Result<Ex, EngineError> {
    let tree = to_tree::to_tree_in(expr, indices)?;
    Ok(ctx.from_tree(&tree))
}

/// Whether `ex` is proved not real: the imaginary part of [`Ex::as_real_imag`], simplified,
/// is proved nonzero. [`Ex::is_real`] stays `None` for a value such as `sqrt(-p)` with `p`
/// declared positive, so the imaginary part decides instead.
pub(crate) fn proved_not_real(ex: &Ex) -> bool {
    ex.as_real_imag().1.simplify().is_zero() == Some(false)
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
///
/// A term of an angle argument that holds a rescaled variable (see [`rescaled_variables`])
/// gets no `pi/180` factor: the variable already stands for radians, so `sin(2*x + 30)` goes
/// in as `sin(2*x + 30*pi/180)` with `x` meaning `t = x*pi/180`. With an empty `rescaled`
/// this is the plain conversion.
pub(crate) fn in_radians(expr: &Expr, rescaled: &BTreeSet<String>) -> Expr {
    expr.map_bottom_up(|node| match node {
        Expr::Node(head, children) => match head {
            Head::Fn(name) if ANGLE_FUNCTIONS.contains(&name.as_str()) => {
                let children = match children.as_slice() {
                    [Expr::Node(Head::Add, terms)] => vec![add(terms
                        .iter()
                        .map(|term| term_in_radians(term, rescaled))
                        .collect())],
                    [a] => vec![term_in_radians(a, rescaled)],
                    _ => children,
                };
                Expr::Node(Head::Fn(name), children)
            }
            Head::Fn(name) if INVERSE_ANGLE_FUNCTIONS.contains(&name.as_str()) => {
                mul(vec![Expr::Node(Head::Fn(name), children), rad_to_deg()])
            }
            _ => Expr::Node(head, children),
        },
        leaf => leaf,
    })
}

/// One term of an angle argument on the way to radians: `term*pi/180`, unless the term holds
/// a rescaled variable — that variable already stands for radians, so the term goes in as it
/// is.
fn term_in_radians(term: &Expr, rescaled: &BTreeSet<String>) -> Expr {
    if holds_rescaled(term, rescaled) {
        term.clone()
    } else {
        mul(vec![term.clone(), deg_to_rad()])
    }
}

/// Whether `expr` holds a rescaled variable anywhere.
fn holds_rescaled(expr: &Expr, rescaled: &BTreeSet<String>) -> bool {
    rescaled.iter().any(|name| contains_sym(expr, name))
}

/// The session settings with the angle unit set to Radian: what the degree-mode boundary runs
/// an operation with (see [`crate::engine`]), and what a path that converts its own subterms
/// to radians (see [`to_radians`]) passes to the simplification.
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
/// with every inverse value scaled by `pi/180` and every other part converted (see
/// [`to_degrees`]).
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
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _) if INVERSE_ANGLE_FUNCTIONS.contains(&name.as_str()))
    })
}

/// `expr` simplified with the default options under `radian` settings, kept as it is when
/// the simplification fails or gives other than one result — the same value either way.
fn tidy(expr: Expr, radian: &EvalSettings) -> Expr {
    ops::lists::simplify_one(&expr, radian, &mut Vec::new()).unwrap_or(expr)
}

/// The degrees-to-radians factor as an expression: `pi/180`.
fn deg_to_rad() -> Expr {
    div(sym("pi"), int(180))
}

/// The radians-to-degrees factor as an expression: `180/pi`.
fn rad_to_deg() -> Expr {
    div(int(180), sym("pi"))
}

// ---------------------------------------------------------------- rescaled variables

/// The variables of `exprs` the degree-mode boundary hands to the engine as radians — `t =
/// x*pi/180` in place of `x` (see [`in_radians`]) — so the engine sees `sin(2*x)` as twice
/// `sin(x)` and solves and expands multiples of an angle.
///
/// A variable qualifies when every occurrence of it is linear inside the argument of its
/// enclosing angle functions: a term of that argument where the variable appears once —
/// alone, as a factor of a product, as the numerator of a quotient, or negated — with the
/// other factors free of it, and never inside a power, a function or a nested sum. An
/// occurrence outside every angle argument disqualifies it, and a binder variable's own
/// occurrence is one, so `x*sin(x)`, `sin(x^2)`, `sin(sin(x))` and `diff(sin(x), x)` keep
/// `x` unscaled, as do the generator variables of `sum(sin(k*x), k, 1, 3)`. A term holding
/// two qualifying variables disqualifies both (`sin(x*y)`): rescaling both would leave the
/// term without the one `pi/180` factor it is due. A variable the request declares integer
/// (rescaling loses that) or with a bound (the bound is a number of degrees) and a `@`
/// parameter never qualify.
pub(crate) fn rescaled_variables(exprs: &[&Expr], settings: &EvalSettings) -> BTreeSet<String> {
    let mut scan = VariableScan::default();
    for expr in exprs {
        scan.walk(expr, false);
    }
    let mut rescaled: BTreeSet<String> = scan.inside.difference(&scan.outside).cloned().collect();
    rescaled.retain(|name| !scan.nonlinear.contains(name));
    rescaled.retain(|name| !name.starts_with('@'));
    rescaled.retain(|name| {
        !settings.assumptions.iter().any(|assumption| {
            assumption.var.as_str() == name
                && matches!(
                    assumption.domain,
                    VarDomain::Integer | VarDomain::Above { .. } | VarDomain::Below { .. }
                )
        })
    });
    // A term holding two candidates disqualifies both.
    for names in &scan.terms {
        let held: Vec<&String> = names
            .iter()
            .filter(|name| rescaled.contains(name.as_str()))
            .collect();
        if held.len() > 1 {
            for name in held {
                rescaled.remove(name);
            }
        }
    }
    rescaled
}

/// The angle-argument terms of `expr` that hold `name`, when `name` occurs inside angle
/// arguments only, and linearly each time; `None` otherwise.
pub(crate) fn linear_angle_terms<'a>(expr: &'a Expr, name: &str) -> Option<Vec<&'a Expr>> {
    let mut scan = VariableScan::default();
    scan.walk(expr, false);
    let linear = scan.inside.contains(name)
        && !scan.outside.contains(name)
        && !scan.nonlinear.contains(name);
    linear.then(|| {
        scan.angle_terms
            .into_iter()
            .filter(|term| contains_sym(term, name))
            .collect()
    })
}

/// The scan behind [`rescaled_variables`] and [`linear_angle_terms`]: `inside` takes every
/// variable name with an occurrence inside an angle argument, `outside` every name with an
/// occurrence outside all angle arguments (the walk starts outside; an angle function's
/// arguments are walked inside), `nonlinear` every name with an occurrence that is not linear
/// in some enclosing angle argument's term, `terms` the variable names of each angle-argument
/// term holding two or more of them, and `angle_terms` every angle-argument term itself.
#[derive(Default)]
struct VariableScan<'a> {
    angle_terms: Vec<&'a Expr>,
    inside: BTreeSet<String>,
    outside: BTreeSet<String>,
    nonlinear: BTreeSet<String>,
    terms: Vec<BTreeSet<String>>,
}

impl<'a> VariableScan<'a> {
    /// Walks `expr`, collecting into the scan; `angle` is true inside an angle function's
    /// argument.
    fn walk(&mut self, expr: &'a Expr, angle: bool) {
        match expr {
            Expr::Sym(name) => {
                if CONSTANTS.contains(&name.as_str()) {
                    return;
                }
                if angle {
                    self.inside.insert(name.as_str().to_owned());
                } else {
                    self.outside.insert(name.as_str().to_owned());
                }
            }
            Expr::Node(Head::Fn(name), children) if ANGLE_FUNCTIONS.contains(&name.as_str()) => {
                for child in children {
                    let argument_terms: Vec<&Expr> = match child {
                        Expr::Node(Head::Add, terms) => terms.iter().collect(),
                        other => vec![other],
                    };
                    for term in argument_terms {
                        self.angle_terms.push(term);
                        let names: BTreeSet<String> =
                            all_names(term).into_iter().map(str::to_owned).collect();
                        for name in &names {
                            if !linear_in_term(term, name) {
                                self.nonlinear.insert(name.clone());
                            }
                        }
                        if names.len() > 1 {
                            self.terms.push(names);
                        }
                    }
                    self.walk(child, true);
                }
            }
            Expr::Node(head, children) => {
                for (i, child) in children.iter().enumerate() {
                    // A declaration's domain, interval and range ends and a limit's direction are
                    // words, never variables.
                    if *head == Head::Declare && i > 0 || *head == Head::Limit && i == 3 {
                        continue;
                    }
                    self.walk(child, angle);
                }
            }
            _ => {}
        }
    }
}

/// Whether `name` occurs in `term` exactly once, on a path of product factors, quotient
/// numerators and negations — the linear occurrence the rescaling is exact for. The other
/// factors of a product and the denominator of a quotient must be free of `name`, and no
/// power, function or sum may lie on the path.
fn linear_in_term(term: &Expr, name: &str) -> bool {
    match term {
        Expr::Sym(other) => other.as_str() == name,
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [child] => linear_in_term(child, name),
            _ => false,
        },
        Expr::Node(Head::Mul, factors) => {
            let mut held = factors.iter().filter(|factor| contains_sym(factor, name));
            match (held.next(), held.next()) {
                (Some(factor), None) => linear_in_term(factor, name),
                _ => false,
            }
        }
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [numerator, denominator] => {
                !contains_sym(denominator, name) && linear_in_term(numerator, name)
            }
            _ => false,
        },
        _ => false,
    }
}

// ---------------------------------------------------------------- results back in degrees

/// An engine result in radians converted back to the user's degrees, with the rescaled
/// variables (see [`rescaled_variables`]) put back: a solution piece keeps its bare unknown
/// and scales each value by `180/pi`, any other result substitutes each rescaled variable `t`
/// by `t*pi/180`, simplifying the whole expression when a rescaled variable is left outside an
/// angle argument, so no `x*pi/180*180/pi` shape reaches the user. With an empty `rescaled`
/// this is [`to_degrees`].
pub(crate) fn result_to_degrees(
    expr: &Expr,
    rescaled: &BTreeSet<String>,
    radian: &EvalSettings,
) -> Expr {
    if rescaled.is_empty() {
        return to_degrees(expr, radian);
    }
    if let Expr::Node(head, children) = expr {
        if let Some(entry) = identity_entry_to_degrees(head, children, rescaled, radian) {
            return entry;
        }
        if let Some(piece) = solution_piece_to_degrees(head, children, rescaled, radian) {
            return piece;
        }
        if matches!(head, Head::Vector | Head::Matrix) {
            return Expr::Node(
                head.clone(),
                children
                    .iter()
                    .map(|item| result_to_degrees(item, rescaled, radian))
                    .collect(),
            );
        }
    }
    other_result_to_degrees(expr, rescaled, radian)
}

/// An identity's answer `unknown = piecewise(@1, condition)` converted back: the unknown and
/// the arbitrary constant stay plain, and the condition converts like any result, with the
/// constant counting as a rescaled variable when the unknown is one — it stands where the
/// unknown stood in the request's radians form, so the condition reads as typed. Any other
/// node is `None`.
fn identity_entry_to_degrees(
    head: &Head,
    children: &[Expr],
    rescaled: &BTreeSet<String>,
    radian: &EvalSettings,
) -> Option<Expr> {
    let (Head::Eq, [left @ Expr::Sym(unknown), Expr::Node(piecewise, arguments)]) =
        (head, children)
    else {
        return None;
    };
    if !ops::piecewise::is_piecewise_head(piecewise) {
        return None;
    }
    let [value @ Expr::Sym(constant), condition] = arguments.as_slice() else {
        return None;
    };
    if !acas_expr::lexer::is_arbitrary_constant(constant.as_str()) {
        return None;
    }
    let mut inner = rescaled.clone();
    if rescaled.contains(unknown.as_str()) {
        inner.insert(constant.as_str().to_owned());
    }
    let condition = result_to_degrees(condition, &inner, radian);
    Some(Expr::Node(
        Head::Eq,
        vec![
            left.clone(),
            Expr::Node(piecewise.clone(), vec![value.clone(), condition]),
        ],
    ))
}

/// A solution piece converted back: a relation whose left side is the bare rescaled unknown,
/// or a chain with the bare unknown in the middle — the unknown's side kept as the bare name,
/// each value side with the other rescaled variables substituted, scaled by `180/pi`,
/// simplified, and converted (see [`to_degrees`]). Any other node is `None`.
fn solution_piece_to_degrees(
    head: &Head,
    children: &[Expr],
    rescaled: &BTreeSet<String>,
    radian: &EvalSettings,
) -> Option<Expr> {
    fn bare<'a>(expr: &'a Expr, rescaled: &BTreeSet<String>) -> Option<&'a str> {
        match expr {
            Expr::Sym(name) if rescaled.contains(name.as_str()) => Some(name.as_str()),
            _ => None,
        }
    }
    let value = |expr: &Expr, except: &str| {
        let substituted = substitute_rescaled(expr, rescaled, Some(except));
        to_degrees(&tidy(mul(vec![substituted, rad_to_deg()]), radian), radian)
    };
    match (head, children) {
        (Head::Eq | Head::Lt | Head::Le | Head::Gt | Head::Ge, [left, right]) => {
            let unknown = bare(left, rescaled)?;
            Some(Expr::Node(
                head.clone(),
                vec![left.clone(), value(right, unknown)],
            ))
        }
        (Head::Chain(_), [lower, middle, upper]) => {
            let unknown = bare(middle, rescaled)?;
            Some(Expr::Node(
                head.clone(),
                vec![value(lower, unknown), middle.clone(), value(upper, unknown)],
            ))
        }
        _ => None,
    }
}

/// A result that is no solution piece: every rescaled variable `t` substituted by `t*pi/180`,
/// the whole expression simplified when a rescaled variable is left outside an angle argument
/// (`to_degrees` simplifies only angle arguments and products holding inverse functions), then
/// converted (see [`to_degrees`]).
fn other_result_to_degrees(
    expr: &Expr,
    rescaled: &BTreeSet<String>,
    radian: &EvalSettings,
) -> Expr {
    let substituted = substitute_rescaled(expr, rescaled, None);
    let cleaned = if exposed(&substituted, rescaled) {
        tidy(substituted, radian)
    } else {
        substituted
    };
    to_degrees(&cleaned, radian)
}

/// `expr` with every rescaled variable but `except` replaced by itself times `pi/180` — the
/// user-space form of the engine's radians value of that variable.
fn substitute_rescaled(expr: &Expr, rescaled: &BTreeSet<String>, except: Option<&str>) -> Expr {
    let pairs: Vec<(Expr, Expr)> = rescaled
        .iter()
        .filter(|name| except != Some(name.as_str()))
        .map(|name| (sym(name), mul(vec![sym(name), deg_to_rad()])))
        .collect();
    substitute(expr, &pairs)
}

/// Whether a rescaled variable occurs in `expr` outside every angle function argument.
fn exposed(expr: &Expr, rescaled: &BTreeSet<String>) -> bool {
    fn go(expr: &Expr, angle: bool, rescaled: &BTreeSet<String>) -> bool {
        match expr {
            Expr::Sym(name) => !angle && rescaled.contains(name.as_str()),
            Expr::Node(Head::Fn(name), children) if ANGLE_FUNCTIONS.contains(&name.as_str()) => {
                children.iter().any(|child| go(child, true, rescaled))
            }
            Expr::Node(_, children) => children.iter().any(|child| go(child, angle, rescaled)),
            _ => false,
        }
    }
    go(expr, false, rescaled)
}

/// A SolveGeneral interval bound on the way in when the unknown is rescaled: the bound in the
/// user's degrees scaled by `pi/180` into the unknown's radians.
pub(crate) fn interval_bound_in_radians(bound: &Expr) -> Expr {
    mul(vec![bound.clone(), deg_to_rad()])
}
