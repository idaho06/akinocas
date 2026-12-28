//! Warnings for answers a reader may not expect: a result that is unbounded or
//! undefined though the expression as asked is neither, a definite integral left
//! unevaluated over a point where its integrand is not defined, a principal root
//! where a real one exists, and an argument of the wrong kind — a function of one
//! number left holding a list or a matrix, and a list command left unevaluated
//! whose bound or count can never work. No computation here fails the operation:
//! any error gives no warning.

use acas_engine::{Domain, EvalSettings, SPECIAL_VALUE_WARNINGS};
use acas_expr::{Expr, Head, print_canonical};
use num_bigint::{BigInt, Sign};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use super::simplify::{numeric_root, numeric_value, real_value};
use crate::context::from_ex;
use crate::present::{contains_sym, present};

/// The most points a warning names; symplex lists them in ascending order.
pub(crate) const MAX_POLES: usize = 3;

/// The form a point takes in a warning.
pub(crate) fn print_point(point: &Ex) -> Option<String> {
    Some(print_canonical(&present(from_ex(point).ok()?)))
}

/// The unbounded/undefined warnings for `results` that hold a special constant the
/// expression as asked does not hold.
pub(crate) fn special_value_warnings(asked: &Expr, results: &[Expr]) -> Vec<String> {
    SPECIAL_VALUE_WARNINGS
        .into_iter()
        .filter(|(name, _)| {
            !contains_sym(asked, name) && results.iter().any(|r| contains_sym(r, name))
        })
        .map(|(_, warning)| warning.to_owned())
        .collect()
}

/// The real-root warnings for every numeric odd root of a negative number in `asked`,
/// when the domain is not complex. The value named is the real value of the power (see
/// [`real_value`]); a root whose value does not compute gives no warning.
pub(crate) fn real_root_warnings(asked: &Expr, settings: &EvalSettings) -> Vec<String> {
    if settings.domain == Domain::Complex {
        return Vec::new();
    }
    let mut warnings = Vec::new();
    collect_real_roots(asked, &mut warnings);
    warnings
}

/// Walks `expr` pre-order, pushing the real-root warning of every numeric odd root of
/// a negative number into `warnings`.
fn collect_real_roots(expr: &Expr, warnings: &mut Vec<String>) {
    if let Some(exp) = numeric_root(expr)
        && exp.denom().bit(0)
        && let Ok(value) = real_value(expr, &exp)
    {
        let text = print_canonical(&present(value));
        warnings.push(format!(
            "the real root is {text}: use Simplify with Branch Real"
        ));
    }
    if let Expr::Node(_, children) = expr {
        for child in children {
            collect_real_roots(child, warnings);
        }
    }
}

/// The singular points of `integrand` in `var` inside `interval`, when symplex lists them as a
/// decided finite set; `None` when the listing fails, is unevaluated or is not finite.
pub(crate) fn singular_points(integrand: &Ex, var: &Ex, interval: &SetEx) -> Option<Vec<Ex>> {
    let singular = integrand.singularities(var, Some(interval)).ok()?;
    if singular.has_unevaluated() {
        return None;
    }
    singular.as_finite_set()
}

/// The pole warning for a definite integral left unevaluated: the points inside the
/// open interval `(lo, hi)` where the integrand is not defined, in ascending order.
/// `None` when the singularities do not compute, are empty, or are not a decided
/// finite set.
pub(crate) fn pole_warning(
    ctx: &Context,
    integrand: &Ex,
    var: &Ex,
    var_name: &str,
    lo: &Ex,
    hi: &Ex,
) -> Option<String> {
    let interval = ctx.interval(lo, hi, IntervalKind::Open);
    let points = singular_points(integrand, var, &interval)?;
    if points.is_empty() {
        return None;
    }
    let named: Vec<String> = points
        .iter()
        .take(MAX_POLES)
        .map(print_point)
        .collect::<Option<Vec<_>>>()?;
    Some(format!(
        "the integrand is not defined at {var_name} = {} inside the interval",
        named.join(", ")
    ))
}

/// The built-in functions that take a number and never a list or a matrix: the
/// elementary functions, the trigonometric, inverse trigonometric and hyperbolic
/// ones, the rounding functions, the complex parts and the integer functions.
/// `factorial` is its own head ([`Head::Factorial`]) and `sqrt` can sit in a power
/// (see [`is_sqrt_exponent`]), so neither appears as a name here. Matrix functions
/// and the functions that legitimately take a list are not here. The approximate
/// walk keeps a call of one of these holding a list as typed, since no evaluation
/// removes the list (see [`super::approximate`]).
#[rustfmt::skip]
pub(crate) const NUMBER_FUNCTIONS: &[&str] = &[
    // elementary and rounding
    "abs", "sqrt", "exp", "ln", "log", "sign", "floor", "ceil",
    // trigonometric and inverse trigonometric
    "sin", "cos", "tan", "cot", "sec", "csc",
    "asin", "acos", "atan", "acot", "asec", "acsc",
    // hyperbolic and inverse hyperbolic
    "sinh", "cosh", "tanh", "coth", "sech", "csch",
    "asinh", "acosh", "atanh", "acoth", "asech", "acsch",
    // complex parts
    "re", "im", "conj", "phase",
    // integers
    "mod", "gcd", "lcm", "comb", "perm",
];

/// The wrong-kind warnings for `results`: every result expression is walked, and a
/// built-in function of one number left holding a list or matrix argument is named,
/// as is a `vector`, `iterate` or `iterates` call left unevaluated whose bound or
/// count can never work. Only literal lists, matrices and numbers trigger: a
/// symbolic bound may still get a value, so it stays silent. The texts are not
/// deduplicated here; the caller joins them (see [`super::simplify::joined_warnings`]).
pub(crate) fn wrong_kind_warnings(results: &[Expr]) -> Vec<String> {
    let mut warnings = Vec::new();
    for result in results {
        collect_wrong_kind(result, &mut warnings);
    }
    warnings
}

/// Walks `expr` pre-order, pushing the wrong-kind warning of every node into
/// `warnings`.
fn collect_wrong_kind(expr: &Expr, warnings: &mut Vec<String>) {
    let Expr::Node(head, children) = expr else {
        return;
    };
    match head {
        Head::Fn(name) => match name.as_str() {
            "vector" => vector_warnings(children, warnings),
            name @ ("iterate" | "iterates") => iterate_warnings(name, children, warnings),
            name if NUMBER_FUNCTIONS.contains(&name) => {
                number_argument_warnings(name, children, warnings)
            }
            _ => {}
        },
        Head::Factorial => number_argument_warnings("!", children, warnings),
        Head::Pow => sqrt_power_warning(children, warnings),
        _ => {}
    }
    for child in children {
        collect_wrong_kind(child, warnings);
    }
}

/// Whether `expr` is a literal list or matrix, and which word names it.
fn list_kind(expr: &Expr) -> Option<&'static str> {
    match expr {
        Expr::Node(Head::Vector, _) => Some("list"),
        Expr::Node(Head::Matrix, _) => Some("matrix"),
        _ => None,
    }
}

/// The warnings for a function of one number left holding a list or matrix
/// argument, with the name as the user types it. `abs` of a list also points to
/// the length of a vector.
fn number_argument_warnings(name: &str, children: &[Expr], warnings: &mut Vec<String>) {
    for child in children {
        let Some(kind) = list_kind(child) else {
            continue;
        };
        warnings.push(format!("`{name}` takes a number, not a {kind}"));
        if name == "abs" && kind == "list" {
            warnings.push("the length of a vector is `norm`".to_owned());
        }
    }
}

/// The warning for a power that prints as a square root left holding a list or
/// matrix base: the exponent is the literal `1/2`, or `-1/2`, which prints as
/// `1 / sqrt(…)` (see [`crate::present`]).
fn sqrt_power_warning(children: &[Expr], warnings: &mut Vec<String>) {
    let [base, exp] = children else {
        return;
    };
    if let Some(kind) = list_kind(base)
        && is_sqrt_exponent(exp)
    {
        warnings.push(format!("`sqrt` takes a number, not a {kind}"));
    }
}

/// Whether `exp` is the literal exponent `1/2` or `-1/2`: the forms a power prints
/// with as `sqrt`.
fn is_sqrt_exponent(exp: &Expr) -> bool {
    fn is_half(expr: &Expr) -> bool {
        matches!(expr, Expr::Rational(q) if q.numer() == &BigInt::from(1) && q.denom() == &BigInt::from(2))
    }
    match exp {
        Expr::Node(Head::Neg, inner) => matches!(inner.as_slice(), [e] if is_half(e)),
        _ => is_half(exp),
    }
}

/// The warnings for a `vector` call left unevaluated. The one-bound form
/// `vector(e, k, n)` needs `n` as a count (see [`count_warning`]); in the range
/// forms the trailing arguments are bounds and a step, which may be any exact
/// numbers, so only a list or matrix warns there.
fn vector_warnings(children: &[Expr], warnings: &mut Vec<String>) {
    if !generator_bounds_checked(children) {
        return;
    }
    let [_, _, rest @ ..] = children else {
        return;
    };
    match rest {
        [count] => count_warning("vector", count, warnings),
        bounds => {
            for bound in bounds {
                needs_number_warning("vector", bound, warnings);
            }
        }
    }
}

/// The warnings for an `iterate` or `iterates` call left unevaluated: its count can
/// never work. The start may be anything, so only the count of the four-argument
/// form is checked; the count-less `iterates(f, x, x0)` runs until a term repeats.
fn iterate_warnings(name: &str, children: &[Expr], warnings: &mut Vec<String>) {
    if !generator_bounds_checked(children) {
        return;
    }
    if let [_, _, _, count] = children {
        count_warning(name, count, warnings);
    }
}

/// Whether the bounds of a generator call left unevaluated are checked: the call is
/// well formed (its variable is a symbol) and no value given to the variable is
/// blocked inside its body (see [`super::lists::holds_open_binder`]). A call whose
/// body holds such an open binder stays as typed whatever its bounds are, so they
/// are not what keeps it from working.
fn generator_bounds_checked(children: &[Expr]) -> bool {
    let [body, Expr::Sym(var), ..] = children else {
        return false;
    };
    !super::lists::holds_open_binder(body, var)
}

/// The warning for a count that can never work: a list or matrix, or a literal
/// number that is not a non-negative whole number. Anything else — a symbol, an
/// expression that may still get a value — stays silent.
fn count_warning(name: &str, count: &Expr, warnings: &mut Vec<String>) {
    if needs_number_warning(name, count, warnings) {
        return;
    }
    if let Some(value) = numeric_value(count)
        && (!value.is_integer() || value.numer().sign() == Sign::Minus)
    {
        warnings.push(format!(
            "`{name}` needs a non-negative whole number for its count"
        ));
    }
}

/// The warning for a list or matrix where a number belongs; whether it warned.
fn needs_number_warning(name: &str, arg: &Expr, warnings: &mut Vec<String>) -> bool {
    let Some(kind) = list_kind(arg) else {
        return false;
    };
    warnings.push(format!("`{name}` needs a number, not a {kind}"));
    true
}
