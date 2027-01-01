//! The conditions under which an equation is real or defined, collected from its typed form
//! before the conversion to symplex cancels terms. When the request declares an unknown real
//! or narrower, a solution at which the typed equation is not real is left out; a solution at
//! which the typed equation is undefined — a vanishing denominator, logarithm argument or
//! trigonometric or hyperbolic pole — is left out for every unknown, declared or not. A
//! condition is evaluated at candidate values ([`condition_verdict`]) or listed as a set that
//! cuts a solution set ([`domain_sets`]); only one whose argument holds an unknown shapes the
//! solutions. A definedness condition on parameters alone is named in a warning instead (see
//! [`holds_only_where`]). A binder's body over its bound variable and a `piecewise` value
//! branch are skipped: their conditions hold per iteration or per branch, not for the whole
//! equation.

use acas_i18n::Text;
use std::cell::LazyCell;
use std::collections::BTreeSet;

use acas_engine::{Domain, EngineError, EngineResponse, EvalSettings};
use acas_expr::ast::BinderRole;
use acas_expr::build::{add, func, int, neg, pow};
use acas_expr::{Expr, Head};
use num_bigint::Sign;
use num_integer::Integer;
use num_rational::BigRational;
use symplex::context::Context;
use symplex::expr::{Ex, ExprType, SetEx};
use symplex::tree::ExprTree;

use crate::context::{declared_context, free_names, from_ex, to_ex};

use super::declared::{
    could_not_check_domain, holds_arbitrary_constant, holds_integer_parameter, holds_symbol,
};
use super::inequality::relation_set;
use super::piecewise::is_piecewise_head;
use super::simplify::numeric_value;
use super::solve::substitute_constants;
use super::special_values::readable_condition;

/// One condition on the equation: at a solution the argument must have the kind's sign for
/// the typed equation to be real there, or must be nonzero for it to be defined there.
#[derive(PartialEq)]
pub(crate) struct Condition {
    /// The argument the condition is required of: a subexpression of the equation, or the
    /// domain form of a function (`1 - u^2` for `asin(u)`, `cos(u)` for `tan(u)`).
    pub(crate) argument: Expr,
    /// The sign required of the argument.
    pub(crate) kind: Kind,
}

impl Condition {
    /// Whether the argument holds `name`.
    pub(crate) fn mentions(&self, name: &str) -> bool {
        free_names(&self.argument).contains(name)
    }
}

/// The sign a [`Condition`] requires of its argument.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `>= 0`: an even root's radicand, the `1 - u^2` of `asin` and `acos`, the `u - 1` of
    /// `acosh`. A zero radicand is allowed.
    NonNegative,
    /// `> 0`: a logarithm's argument and base, the `1 - u^2` of `atanh`.
    Positive,
    /// `/= 0`: a denominator, the base of a negative power, a logarithm's argument, base and
    /// base minus one, the `cos(u)` of `tan(u)` and `sec(u)`, the `sin(u)` of `cot(u)` and
    /// `csc(u)`, the `sinh(u)` of `coth(u)` and `csch(u)`. These are the conditions of
    /// definedness and apply to every unknown; the other kinds are those of realness.
    NonZero,
}

/// The conditions on `expr`, each once, in traversal order: a node's own conditions before
/// its children's. All are collected; which count is the caller's filter.
pub(crate) fn of(expr: &Expr) -> Vec<Condition> {
    let mut conditions = Vec::new();
    collect(expr, &mut conditions);
    conditions
}

/// Collects the conditions of `expr` and of the children that hold for the whole expression:
/// not a binder's body over its bound variable, not a `piecewise` value branch.
fn collect(expr: &Expr, conditions: &mut Vec<Condition>) {
    for condition in own_conditions(expr) {
        if !conditions.contains(&condition) {
            conditions.push(condition);
        }
    }
    let Expr::Node(head, children) = expr else {
        return;
    };
    let piecewise = is_piecewise_head(head);
    let binder = expr.bound_variable().is_some();
    for (index, child) in children.iter().enumerate() {
        if (piecewise && index % 2 == 0)
            || (binder && expr.binder_role(index) == Some(BinderRole::Body))
        {
            continue;
        }
        collect(child, conditions);
    }
}

/// One condition requiring `kind`'s sign of `argument`.
fn condition(argument: &Expr, kind: Kind) -> Condition {
    Condition {
        argument: argument.clone(),
        kind,
    }
}

/// The conditions a node itself imposes, before its children's. For realness: `sqrt(u)` and
/// an even root `u^(p/q)` need `u >= 0`; `ln(u)` and `log(u)` need `u > 0`, `log(u, b)` also
/// `b > 0`; `asin(u)` and `acos(u)` need `1 - u^2 >= 0`, `atanh(u)` `1 - u^2 > 0`, `acosh(u)`
/// `u - 1 >= 0`. Odd roots are not restricted. For definedness: a quotient `a / b` and a
/// power `b^e` with a negative exponent need `b /= 0`; `ln(u)` and `log(u)` need `u /= 0`,
/// `log(u, b)` also `b /= 0` and `b - 1 /= 0`; `tan(u)` and `sec(u)` need `cos(u) /= 0`,
/// `cot(u)` and `csc(u)` `sin(u) /= 0`, `coth(u)` and `csch(u)` `sinh(u) /= 0`.
fn own_conditions(expr: &Expr) -> Vec<Condition> {
    let Expr::Node(head, children) = expr else {
        return Vec::new();
    };
    let pole =
        |function: &str, u: &Expr| vec![condition(&func(function, vec![u.clone()]), Kind::NonZero)];
    match head {
        Head::Fn(name) => match (name.as_str(), children.as_slice()) {
            ("sqrt", [u]) => vec![condition(u, Kind::NonNegative)],
            ("ln" | "log", [u]) => {
                vec![condition(u, Kind::Positive), condition(u, Kind::NonZero)]
            }
            ("log", [u, base]) => vec![
                condition(u, Kind::Positive),
                condition(base, Kind::Positive),
                condition(u, Kind::NonZero),
                condition(base, Kind::NonZero),
                condition(&minus_one(base), Kind::NonZero),
            ],
            ("asin" | "acos", [u]) => vec![condition(&one_minus_square(u), Kind::NonNegative)],
            ("atanh", [u]) => vec![condition(&one_minus_square(u), Kind::Positive)],
            ("acosh", [u]) => vec![condition(&minus_one(u), Kind::NonNegative)],
            ("tan" | "sec", [u]) => pole("cos", u),
            ("cot" | "csc", [u]) => pole("sin", u),
            ("coth" | "csch", [u]) => pole("sinh", u),
            _ => Vec::new(),
        },
        Head::Div => match children.as_slice() {
            [_, denominator] => vec![condition(denominator, Kind::NonZero)],
            _ => Vec::new(),
        },
        Head::Pow => match children.as_slice() {
            [base, exponent] => {
                let root = even_root(exponent).then(|| condition(base, Kind::NonNegative));
                let pole = negative_exponent(exponent).then(|| condition(base, Kind::NonZero));
                root.into_iter().chain(pole).collect()
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// `1 - u^2`, the domain form of `asin(u)`, `acos(u)` and `atanh(u)`.
fn one_minus_square(u: &Expr) -> Expr {
    add(vec![int(1), neg(pow(u.clone(), int(2)))])
}

/// `u - 1`, the domain form of `acosh(u)` and of the base of `log(u, b)`.
fn minus_one(u: &Expr) -> Expr {
    add(vec![u.clone(), neg(int(1))])
}

/// Whether `exponent` is a negative rational number — a power whose base must be nonzero.
fn negative_exponent(exponent: &Expr) -> bool {
    rational(exponent).is_some_and(|value| value.numer().sign() == Sign::Minus)
}

/// Whether `exponent` is a rational `p/q` in lowest terms with `q` even — an even root, whose
/// radicand must be non-negative.
fn even_root(exponent: &Expr) -> bool {
    // The common cases first, without building or cloning a BigRational.
    match exponent {
        Expr::Int(_) => false,
        Expr::Rational(value) => value.denom().is_even(),
        _ => rational(exponent).is_some_and(|value| value.denom().is_even()),
    }
}

/// The exact rational value of a number literal in any form the tree holds: an integer, a
/// rational, an exact decimal, or a quotient or negation of these — not a product of them,
/// which [`numeric_value`] also reads. `None` for anything else, so a symbolic exponent
/// imposes no condition.
fn rational(expr: &Expr) -> Option<BigRational> {
    if expr.any(|node| matches!(node, Expr::Node(Head::Mul, _))) {
        return None;
    }
    numeric_value(expr)
}

/// The factors of `value` as typed, each of which must not vanish for `value` not to: those of
/// a product or of a quotient's numerator, and the base of a power with a positive exponent, of
/// a square root or of an `abs`.
pub(crate) fn nonzero_factors(value: &Expr) -> Vec<Expr> {
    let Expr::Node(head, children) = value else {
        return vec![value.clone()];
    };
    match (head, children.as_slice()) {
        (Head::Mul, factors) => factors.iter().flat_map(nonzero_factors).collect(),
        (Head::Neg, [inner]) | (Head::Div, [inner, _]) => nonzero_factors(inner),
        (Head::Pow, [base, exponent])
            if rational(exponent).is_some_and(|value| value.numer().sign() == Sign::Plus) =>
        {
            nonzero_factors(base)
        }
        (Head::Fn(name), [inner]) if matches!(name.as_str(), "sqrt" | "abs") => {
            nonzero_factors(inner)
        }
        _ => vec![value.clone()],
    }
}

/// The domain conditions of the typed expression as sets to cut the solution set by, and the
/// warning when one could not be listed. An inequality is read over the reals, so both
/// condition classes apply, declared or not (see [`condition_sets`]).
pub(crate) fn domain_sets(
    expr: &Expr,
    ctx: &Context,
    var: &Ex,
    unknown: &str,
) -> Result<(Vec<SetEx>, Option<Text>), EngineError> {
    let (defined, real): (Vec<_>, Vec<_>) = of(expr)
        .into_iter()
        .partition(|condition| condition.kind == Kind::NonZero);
    condition_sets(real.iter().chain(&defined), ctx, var, unknown)
}

/// The given conditions as sets to cut a solution set by, and the warning when one could not
/// be listed: each condition whose argument holds the unknown gives a set when symplex can
/// list it as intervals — `> 0` for a positive argument, `>= 0` for a non-negative one, the
/// reals without its zeros for a nonzero one. A condition on parameters alone says nothing
/// about the solutions and is ignored; one symplex cannot list is skipped and reported, so
/// the answer keeps its pieces with a warning rather than turning into an echo.
pub(crate) fn condition_sets<'a>(
    conditions: impl Iterator<Item = &'a Condition>,
    ctx: &Context,
    var: &Ex,
    unknown: &str,
) -> Result<(Vec<SetEx>, Option<Text>), EngineError> {
    let mut sets = Vec::new();
    let mut skipped = false;
    for condition in conditions {
        if !condition.mentions(unknown) {
            continue;
        }
        let Ok(argument) = to_ex(ctx, &condition.argument) else {
            skipped = true;
            continue;
        };
        let set = match condition.kind {
            Kind::Positive => relation_set(&argument, var, &Head::Gt)?,
            Kind::NonNegative => relation_set(&argument, var, &Head::Ge)?,
            Kind::NonZero => ctx.reals().difference(&argument.solve_as_set(var)),
        };
        let set = set.simplify();
        if !listable(&set) {
            skipped = true;
            continue;
        }
        sets.push(set);
    }
    let warning = skipped.then(could_not_check_domain);
    Ok((sets, warning))
}

/// Whether `expr` imposes a domain condition on the unknown.
pub(crate) fn has_conditions(expr: &Expr, unknown: &str) -> bool {
    of(expr).iter().any(|condition| condition.mentions(unknown))
}

/// `set` cut by the domain sets, with `warning`. A cut that leaves no intervals where `set`
/// has them — a parameter can do that — is not applied, and the warning says the domain is
/// unchecked: the domain never turns an answer into an echo.
pub(crate) fn cut_by_domain(
    set: SetEx,
    cuts: &[SetEx],
    warning: Option<Text>,
) -> (SetEx, Option<Text>) {
    let cut = intersect_all(set.clone(), cuts);
    if !listable(&cut) && set.as_intervals().is_some() {
        (set, Some(could_not_check_domain()))
    } else {
        (cut, warning)
    }
}

/// The intersection of `base` with each of `sets`, simplified: one solution set cut by every
/// other.
pub(crate) fn intersect_all(base: SetEx, sets: &[SetEx]) -> SetEx {
    let mut combined = base;
    for set in sets {
        combined = combined.intersection(set);
    }
    combined.simplify()
}

/// Whether `set` can be listed as interval pieces.
fn listable(set: &SetEx) -> bool {
    !set.has_unevaluated() && set.as_intervals().is_some()
}

/// The conditions of `collected` that apply — their argument holds a name satisfying
/// `applies` — converted once in `ctx`. One whose argument does not convert cannot be
/// checked and is skipped.
pub(crate) fn applicable_conditions(
    ctx: &Context,
    collected: &[&Condition],
    applies: impl Fn(&str) -> bool,
) -> Vec<(Ex, Kind)> {
    collected
        .iter()
        .filter(|condition| {
            free_names(&condition.argument)
                .iter()
                .any(|name| applies(name))
        })
        .filter_map(|condition| {
            to_ex(ctx, &condition.argument)
                .ok()
                .map(|argument| (argument, condition.kind))
        })
        .collect()
}

/// The arguments of the definedness conditions among `conditions` that `keep` accepts,
/// converted in `ctx`: the values that must not vanish. One that does not convert is skipped.
fn nonzero_arguments(
    ctx: &Context,
    conditions: &[Condition],
    keep: impl Fn(&Condition) -> bool,
) -> Vec<Ex> {
    conditions
        .iter()
        .filter(|condition| condition.kind == Kind::NonZero && keep(condition))
        .filter_map(|condition| to_ex(ctx, &condition.argument).ok())
        .collect()
}

/// Whether the argument of `condition` holds parameters and none of the `unknowns`.
fn on_parameters_alone(condition: &Condition, unknowns: &BTreeSet<&str>) -> bool {
    let names = free_names(&condition.argument);
    !names.is_empty() && names.is_disjoint(unknowns)
}

/// The values that must not vanish among the conditions that hold no unknown but a parameter,
/// converted in `ctx`: they say for which parameter values the answer holds at all.
pub(crate) fn on_parameters(
    ctx: &Context,
    conditions: &[Condition],
    unknowns: &BTreeSet<&str>,
) -> Vec<Ex> {
    nonzero_arguments(ctx, conditions, |condition| {
        on_parameters_alone(condition, unknowns)
    })
}

/// Where an answer holds: each of `values`, which must not vanish, that the answer's
/// `results` do not show by themselves. A value that cannot vanish, and one that vanishes where
/// an earlier one does, drop out. The engine words the warning, in the session's angle unit.
pub(crate) fn holds_only_where(
    values: Vec<Ex>,
    results: &[Expr],
    settings: &EvalSettings,
) -> Vec<Expr> {
    let Some(ctx) = values.first().map(Ex::context) else {
        return Vec::new();
    };
    // What each result requires by itself, read only once a value gets that far.
    let shown = LazyCell::new(|| {
        results
            .iter()
            .map(|result| {
                nonzero_arguments(&ctx, &of(result), |_| true)
                    .iter()
                    .map(readable_condition)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    });
    let mut seen: Vec<Ex> = Vec::new();
    let mut named: Vec<Ex> = Vec::new();
    for value in values {
        if seen.contains(&value) {
            continue;
        }
        seen.push(value.clone());
        let value = readable_condition(&value.simplify());
        if obviously_nonzero(&value)
            || named.iter().any(|other| same_zeros(&value, other))
            || !can_vanish(&value, settings)
        {
            continue;
        }
        let in_every_result = !shown.is_empty()
            && shown
                .iter()
                .all(|required| required.iter().any(|other| same_zeros(&value, other)));
        if !in_every_result {
            named.push(value);
        }
    }
    named
        .iter()
        .filter_map(|value| from_ex(value).ok())
        .collect()
}

/// Adds to `holds_where` the parameter values that `response`, an answer in the `unknowns`,
/// needs (see [`on_parameters`] and [`holds_only_where`]), and returns the response as it is.
/// An answer without results keeps its message alone.
pub(crate) fn with_parameter_conditions(
    response: EngineResponse,
    expr: &Expr,
    unknowns: &[&str],
    settings: &EvalSettings,
    holds_where: &mut Vec<Expr>,
) -> EngineResponse {
    let output = response?;
    let conditions = of(expr);
    let unknowns: BTreeSet<&str> = unknowns.iter().copied().collect();
    if !output.results.is_empty()
        && conditions
            .iter()
            .any(|condition| on_parameters_alone(condition, &unknowns))
    {
        let ctx = declared_context(expr, settings)?;
        let values = on_parameters(&ctx, &conditions, &unknowns);
        holds_where.extend(holds_only_where(values, &output.results, settings));
    }
    Ok(output)
}

/// Whether `a` and `b` certainly vanish at the same values: their ratio is a nonzero number.
pub(crate) fn same_zeros(a: &Ex, b: &Ex) -> bool {
    let ratio = (a / b).simplify().ratsimp();
    ratio.free_symbols().is_empty() && ratio.is_zero() == Some(false)
}

/// The verdict of one condition at one candidate.
pub(crate) enum Verdict {
    /// The candidate stays silently: the condition certainly holds.
    Holds,
    /// Undecided on a value still holding a parameter: the candidate stays, and a condition of
    /// definedness says where the answer holds.
    OnParameters(Ex),
    /// The condition is certainly broken: the candidate is left out.
    Broken,
    /// Undecided, the value holding an arbitrary constant: the declaration's own handling. The
    /// value rides along, for the defined class's warning of where the answer holds.
    UndecidedConstant(Ex),
    /// Undecided otherwise — an integer parameter `@n1` above all: the candidate stays with
    /// the domain warning.
    UndecidedDomain,
}

impl Kind {
    /// The relation head the kind's condition reads as against 0: `≥`, `>` or `≠`.
    pub(crate) fn relation_head(self) -> Head {
        match self {
            Kind::NonNegative => Head::Ge,
            Kind::Positive => Head::Gt,
            Kind::NonZero => Head::Ne,
        }
    }

    /// Whether `value` certainly has the sign the kind requires of a condition's argument.
    fn holds(self, value: &Ex) -> bool {
        match self {
            Kind::NonNegative => value.is_nonnegative() == Some(true),
            Kind::Positive => value.is_positive() == Some(true),
            Kind::NonZero => obviously_nonzero(value),
        }
    }

    /// Whether `value` certainly breaks the sign the kind requires.
    fn broken(self, value: &Ex) -> bool {
        match self {
            Kind::NonNegative => value.is_negative() == Some(true),
            Kind::Positive => value.is_nonpositive() == Some(true),
            Kind::NonZero => value.is_zero() == Some(true),
        }
    }
}

/// Whether `value` is certainly nonzero: symplex's own zero query when it decides, and where
/// it cannot, structurally — `gamma` and `exp` calls, a product or negation of certainly nonzero
/// values, a power of a
/// certainly nonzero base, and a negative integer power at all — `1/b` is never zero, at
/// `b = 0` it is `zoo`. This keeps a family like `x = 1/(2*pi*@n1)` or `x = pi*@n1 + pi/4`
/// (whose `cos` simplifies to `(-1)^@n1*sqrt(2)/2`) from warning about a pole it never meets,
/// while `pi*@n1` at `@n1 = 0` still warns.
fn obviously_nonzero(value: &Ex) -> bool {
    if value.is_zero() == Some(false) {
        return true;
    }
    match value.expr_type() {
        // Neither has a zero, which symplex does not prove of a call with a symbol in it.
        ExprType::Function
            if matches!(
                value.to_tree(),
                Ok(ExprTree::Gamma { .. } | ExprTree::Exp { .. })
            ) =>
        {
            true
        }
        ExprType::Mul | ExprType::Neg => value.args().iter().all(obviously_nonzero),
        ExprType::Pow => {
            let args = value.args();
            let [base, exponent] = args.as_slice() else {
                return false;
            };
            // A negative integer exponent gives `1/base^|e|`, never zero.
            if exponent.is_integer() == Some(true) && exponent.is_negative() == Some(true) {
                return true;
            }
            obviously_nonzero(base)
        }
        _ => false,
    }
}

/// The three-valued verdict of one condition at one candidate: the candidate's values
/// substituted into the condition's argument (once per candidate, see [`super::declared::check_solutions`]),
/// simplified, and queried by the kind's sign. A violation counts only when proved — a
/// floating-point value near zero is not proof, a zero radicand of an even root is allowed,
/// and a nested quotient at a zero denominator reads as `nan` or `zoo` rather than zero, so
/// the inner denominator's own condition catches it. An undecided value is classified by what
/// it still holds, read off its free symbols: an arbitrary constant keeps the
/// declaration's own handling, an integer parameter `@n1` — which may violate the condition
/// only for some members of a family — keeps the candidate with the domain warning, any other
/// parameter (a free name that is not an unknown) keeps it with the value, and anything else
/// keeps it with the domain warning.
pub(crate) fn condition_verdict(
    argument: &Ex,
    kind: Kind,
    substitutions: &[(Ex, Ex)],
    unknowns: &BTreeSet<&str>,
) -> Verdict {
    let value = substitute_constants(argument, substitutions).simplify();
    if kind.broken(&value) {
        return Verdict::Broken;
    }
    if kind.holds(&value) {
        return Verdict::Holds;
    }
    // What the undecided value still holds.
    if holds_arbitrary_constant(&value) {
        return Verdict::UndecidedConstant(value);
    }
    if holds_integer_parameter(&value) {
        return Verdict::UndecidedDomain;
    }
    if holds_symbol(&value, |name| !unknowns.contains(name)) {
        return Verdict::OnParameters(value);
    }
    Verdict::UndecidedDomain
}

/// Whether the zero set of `value` in `symbol` is decided empty — over the reals in the real
/// domain, over all values otherwise. An undecided set counts as not decided empty.
pub(crate) fn zero_set_decided_empty(
    ctx: &Context,
    value: &Ex,
    symbol: &Ex,
    domain: Domain,
) -> bool {
    let zeros = value.solve_as_set(symbol).simplify();
    let over = if domain == Domain::Real {
        ctx.reals().intersection(&zeros).simplify()
    } else {
        zeros
    };
    over.is_empty() == Some(true)
}

/// Whether the condition value `value` can vanish for some value of the arbitrary constants
/// and parameters it holds: not proven nonzero for every value. The proof is a zero set
/// decided empty — in one of its symbols, over the reals in the real domain — so a value that
/// cannot be decided counts as able to vanish.
fn can_vanish(value: &Ex, settings: &EvalSettings) -> bool {
    let ctx = value.context();
    let proven = value
        .free_symbols()
        .iter()
        .any(|symbol| zero_set_decided_empty(&ctx, value, symbol, settings.domain));
    !proven
}
