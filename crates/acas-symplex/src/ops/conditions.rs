//! The conditions under which an equation is real or defined, collected from its typed form
//! before the conversion to symplex cancels terms. When the request declares an unknown real
//! or narrower, a solution at which the typed equation is not real is left out; a solution at
//! which the typed equation is undefined — a vanishing denominator, logarithm argument or
//! trigonometric pole — is left out for every unknown, declared or not. [`super::declared`]
//! evaluates the conditions at the candidate values, in the context the solutions were
//! computed in, keeping only a condition whose argument holds an unknown — one on parameters
//! alone says nothing about the solutions. An equation that simplifies to an identity answers
//! the values where the typed equation holds, read off these conditions (see
//! [`super::solve`]). A binder's body over its bound variable and a `piecewise` value branch
//! are skipped: their conditions hold per iteration or per branch, not for the whole equation.

use acas_expr::ast::BinderRole;
use acas_expr::build::{add, func, int, neg, pow};
use acas_expr::{Expr, Head};
use num_bigint::Sign;
use num_rational::BigRational;
use symplex::num_integer::Integer;

use super::piecewise::is_piecewise_head;
use super::simplify::numeric_value;

/// One condition on the equation: at a solution the argument must have the kind's sign for
/// the typed equation to be real there, or must be nonzero for it to be defined there.
pub(crate) struct Condition {
    /// The argument the condition is required of: a subexpression of the equation, or the
    /// domain form of a function (`1 - u^2` for `asin(u)`, `cos(u)` for `tan(u)`).
    pub(crate) argument: Expr,
    /// The sign required of the argument.
    pub(crate) kind: Kind,
}

/// The sign a [`Condition`] requires of its argument.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `>= 0`: an even root's radicand, the `1 - u^2` of `asin` and `acos`, the `u - 1` of
    /// `acosh`. A zero radicand is allowed.
    NonNegative,
    /// `> 0`: a logarithm's argument and base, the `1 - u^2` of `atanh`.
    Positive,
    /// `/= 0`: a denominator, the base of a negative power, a logarithm's argument and base,
    /// the `cos(u)` of `tan(u)` and `sec(u)`, the `sin(u)` of `cot(u)` and `csc(u)`. These
    /// apply to every unknown, declared or not.
    NonZero,
}

/// The conditions on an equation by class, collected in one traversal — see [`collect`]:
/// each class in traversal order, a node's own conditions before its children's. All are
/// collected; which count is the caller's filter (see [`super::declared`]).
pub(crate) struct Conditions {
    /// Those under which the equation is real: each even root's radicand non-negative, each
    /// logarithm's argument and base positive, and the domain forms of `asin`, `acos`,
    /// `atanh` and `acosh`. Odd roots are not restricted.
    pub(crate) real: Vec<Condition>,
    /// Those under which the equation is defined: each denominator nonzero, the base of a
    /// power with a negative exponent nonzero, each logarithm's argument and base nonzero,
    /// and the poles of the trigonometric functions — `cos(u)` for `tan(u)` and `sec(u)`,
    /// `sin(u)` for `cot(u)` and `csc(u)`.
    pub(crate) defined: Vec<Condition>,
}

/// The conditions on `expr`, both classes in one traversal.
pub(crate) fn of(expr: &Expr) -> Conditions {
    let mut conditions = Conditions {
        real: Vec::new(),
        defined: Vec::new(),
    };
    collect(expr, &mut conditions);
    conditions
}

/// Collects the conditions of `expr` and of the children that hold for the whole expression:
/// not a binder's body over its bound variable, not a `piecewise` value branch.
fn collect(expr: &Expr, conditions: &mut Conditions) {
    conditions.real.extend(own_conditions(expr));
    conditions.defined.extend(own_defined_conditions(expr));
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

/// The conditions a node itself imposes, before its children's: `sqrt(u)` and an even root
/// `u^(p/q)` need `u >= 0`; `ln(u)` and one-argument `log(u)` need `u > 0`, two-argument
/// `log(u, b)` also `b > 0`; `asin(u)` and `acos(u)` need `1 - u^2 >= 0`, `atanh(u)`
/// `1 - u^2 > 0`, `acosh(u)` `u - 1 >= 0`.
fn own_conditions(expr: &Expr) -> Vec<Condition> {
    let Expr::Node(head, children) = expr else {
        return Vec::new();
    };
    match head {
        Head::Fn(name) => match (name.as_str(), children.as_slice()) {
            ("sqrt", [u]) => vec![condition(u, Kind::NonNegative)],
            ("ln" | "log", [u]) => vec![condition(u, Kind::Positive)],
            ("log", [u, base]) => vec![
                condition(u, Kind::Positive),
                condition(base, Kind::Positive),
            ],
            ("asin" | "acos", [u]) => vec![condition(&one_minus_square(u), Kind::NonNegative)],
            ("atanh", [u]) => vec![condition(&one_minus_square(u), Kind::Positive)],
            ("acosh", [u]) => vec![condition(&minus_one(u), Kind::NonNegative)],
            _ => Vec::new(),
        },
        Head::Pow => match children.as_slice() {
            [base, exponent] if even_root(exponent) => vec![condition(base, Kind::NonNegative)],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The definedness conditions a node itself imposes, before its children's: a quotient
/// `a / b` needs `b /= 0`; a power `b^e` with a negative exponent `e` needs `b /= 0`; `ln(u)`
/// and one-argument `log(u)` need `u /= 0`, two-argument `log(u, b)` also `b /= 0`; `tan(u)`
/// and `sec(u)` need `cos(u) /= 0`, `cot(u)` and `csc(u)` `sin(u) /= 0`.
fn own_defined_conditions(expr: &Expr) -> Vec<Condition> {
    let Expr::Node(head, children) = expr else {
        return Vec::new();
    };
    match head {
        Head::Div => match children.as_slice() {
            [_, denominator] => vec![condition(denominator, Kind::NonZero)],
            _ => Vec::new(),
        },
        Head::Pow => match children.as_slice() {
            [base, exponent] if negative_exponent(exponent) => {
                vec![condition(base, Kind::NonZero)]
            }
            _ => Vec::new(),
        },
        Head::Fn(name) => match (name.as_str(), children.as_slice()) {
            ("ln" | "log", [u]) => vec![condition(u, Kind::NonZero)],
            ("log", [u, base]) => vec![
                condition(u, Kind::NonZero),
                condition(base, Kind::NonZero),
                condition(&minus_one(base), Kind::NonZero),
            ],
            ("tan" | "sec", [u]) => {
                vec![condition(&func("cos", vec![u.clone()]), Kind::NonZero)]
            }
            ("cot" | "csc", [u]) => {
                vec![condition(&func("sin", vec![u.clone()]), Kind::NonZero)]
            }
            ("coth" | "csch", [u]) => {
                vec![condition(&func("sinh", vec![u.clone()]), Kind::NonZero)]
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

/// `u - 1`, the domain form of `acosh(u)`.
fn minus_one(u: &Expr) -> Expr {
    add(vec![u.clone(), neg(int(1))])
}

/// Whether `exponent` is a negative rational number — a power whose base must be nonzero.
fn negative_exponent(exponent: &Expr) -> bool {
    match exponent {
        Expr::Int(value) => value.sign() == Sign::Minus,
        Expr::Rational(value) => value.numer().sign() == Sign::Minus,
        _ => rational(exponent).is_some_and(|value| value.numer().sign() == Sign::Minus),
    }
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
