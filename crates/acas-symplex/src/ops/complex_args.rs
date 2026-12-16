//! The split of a function of a complex constant into its rectangular form `re + im*i`:
//! Simplify writes `sin(3+4*i)`, `ln(-2)`, `sqrt(i)`, `asin(2)`, `atan(i/2)` and the like as a
//! real part plus an imaginary part times `i`, keeping the hyperbolic parts as `cosh`/`sinh`.
//! The pass runs after the main pipeline has simplified in symplex and converted back, so an
//! identity symplex knows (`sin(z)^2 + cos(z)^2` → `1`) is found first. A target node is
//! rewritten only when the parts of its value are determined — a variable that is not real
//! leaves the call as typed — and only when the rewrite keeps the value. Invariants: every
//! node is rewritten at most once per Simplify (the rewritten nodes have real arguments, so
//! the pass cannot trigger itself), and when the pass rewrote anything the result goes through
//! the complex-quotient pass and is simplified once more, so no `i` is left in a denominator.

use std::cmp::Ordering;

use acas_engine::{EngineError, EvalSettings};
use acas_expr::{Expr, Head};
use num_bigint::Sign;
use num_rational::BigRational;
use symplex::context::Context;
use symplex::prelude::Ex;

use super::complex::{has_part_call, real_imag_parts, rectangular_sum, to_ex_unscaled};
use super::rational;
use super::simplify::numeric_value;
use crate::context::{free_names, from_ex};
use crate::present::contains_sym;
use crate::to_tree;

/// Splits every function of a complex constant in `expr` into `re + im*i` (see the module
/// docs), walking bottom-up. Returns the rewritten expression together with its simplified
/// symplex value when it rewrote anything — the result is then put through the
/// complex-quotient pass (see [`super::complex::rectangular`]) and simplified once more in
/// `ctx` — and `None` when nothing was rewritten, so the caller keeps its own expression
/// and value. The expression is already in radians, so the conversion back uses
/// [`to_ex_unscaled`].
pub(crate) fn pass(
    expr: &Expr,
    ctx: &Context,
    settings: &EvalSettings,
) -> Result<Option<(Expr, Ex)>, EngineError> {
    let (rewritten, changed) = walk(expr, ctx)?;
    if !changed || to_tree(&rewritten).is_err() {
        // Nothing rewritten, or a subtree no symplex tree can hold: the pass stands down.
        return Ok(None);
    }
    let rectangular = super::complex::rectangular(&rewritten, settings)?;
    let ex = rational::pass(ctx, &to_ex_unscaled(ctx, &rectangular)?.simplify());
    Ok(Some((from_ex(&ex)?, ex)))
}

/// Walks `expr` bottom-up (children first), rewriting every target node (see [`rewrite`]);
/// returns the walked expression and whether anything was rewritten.
fn walk(expr: &Expr, ctx: &Context) -> Result<(Expr, bool), EngineError> {
    match expr {
        Expr::Node(head, children) => {
            let mut changed = false;
            let children = children
                .iter()
                .map(|child| {
                    let (child, child_changed) = walk(child, ctx)?;
                    changed |= child_changed;
                    Ok(child)
                })
                .collect::<Result<Vec<_>, EngineError>>()?;
            let node = Expr::Node(head.clone(), children);
            match rewrite(&node, ctx)? {
                Some(rewritten) => Ok((rewritten, true)),
                None => Ok((node, changed)),
            }
        }
        leaf => Ok((leaf.clone(), false)),
    }
}

/// What a walked node is rewritten as, with the arguments the rewrite needs (see
/// [`rewrite`]).
enum Target<'a> {
    /// A `sin`/`cos`/`tan`/`sinh`/`cosh`/`tanh` call on its argument.
    Trig(&'a Expr),
    /// An `exp` call, or an `e^w` power read as `exp(w)`, on its argument.
    Exp(&'a Expr),
    /// An `ln` call on its argument.
    Ln(&'a Expr),
    /// An `asin`/`acos`/`atan` call (see [`Inverse`]) on its argument.
    Inverse(Inverse, &'a Expr),
    /// A power `base^exp`; a `sqrt(arg)` call is the form with no exponent, read as `1/2`.
    Pow(&'a Expr, Option<&'a Expr>),
}

/// Which inverse trigonometric function a [`Target::Inverse`] node calls.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Inverse {
    /// `asin`.
    Asin,
    /// `acos`.
    Acos,
    /// `atan`.
    Atan,
}

impl Inverse {
    /// The inverse trigonometric function named `name`, if any.
    fn of(name: &str) -> Option<Inverse> {
        match name {
            "asin" => Some(Inverse::Asin),
            "acos" => Some(Inverse::Acos),
            "atan" => Some(Inverse::Atan),
            _ => None,
        }
    }
}

/// The rewrite target of `node`, if any (see [`rewrite`]): a one-argument call of one of the
/// split functions, or a two-argument `Pow`.
fn target(node: &Expr) -> Option<Target<'_>> {
    match node {
        Expr::Node(Head::Fn(name), children) => match children.as_slice() {
            [arg] => match name.as_str() {
                "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh" => Some(Target::Trig(arg)),
                "exp" => Some(Target::Exp(arg)),
                "ln" => Some(Target::Ln(arg)),
                "sqrt" => Some(Target::Pow(arg, None)),
                name => Inverse::of(name).map(|call| Target::Inverse(call, arg)),
            },
            _ => None,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] if is_euler(base) => Some(Target::Exp(exp)),
            [base, exp] => Some(Target::Pow(base, Some(exp))),
            _ => None,
        },
        _ => None,
    }
}

/// Rewrites one walked node when it is a target (see [`target`]); any other node stays as
/// typed. The node's value is converted once in `ctx`, without the trig degree scaling; a
/// subtree no symplex tree can hold leaves the node as typed.
fn rewrite(node: &Expr, ctx: &Context) -> Result<Option<Expr>, EngineError> {
    let Some(target) = target(node) else {
        return Ok(None);
    };
    let Ok(ex) = to_ex_unscaled(ctx, node) else {
        // A subtree no symplex tree can hold: the node stays as typed.
        return Ok(None);
    };
    match target {
        Target::Trig(arg) => split_call(&ex, arg, ctx, None),
        Target::Exp(arg) => split_call(&ex, arg, ctx, Some(has_trig_call)),
        Target::Ln(arg) => ln(&ex, arg),
        Target::Inverse(call, arg) => inverse(call, arg, ctx),
        Target::Pow(base, exp) => power(node, &ex, base, exp, ctx),
    }
}

/// Rewrites the one-argument call with value `ex` on its argument `arg` as `re + im*i` when
/// the argument holds `i` and is not provably real, and the parts of the value pass `refuse`
/// — the `exp` rule refuses a part that holds a `sin`/`cos` call, so `exp(1+i)` and `e^i`
/// stay as typed.
fn split_call(
    ex: &Ex,
    arg: &Expr,
    ctx: &Context,
    refuse: Option<fn(&Expr) -> bool>,
) -> Result<Option<Expr>, EngineError> {
    if !contains_sym(arg, "i") || to_ex_unscaled(ctx, arg)?.is_real_valued() == Some(true) {
        return Ok(None);
    }
    split_ex(ex, refuse)
}

/// Rewrites the `ln` call with value `ex` on its argument `arg` as `re + im*i` when `arg` is
/// a constant (no free variable) that is non-real or a negative number — `ln(1+i)`,
/// `ln(-2)` — and the parts of the value hold no opaque argument call, which refuses the
/// rewrite.
fn ln(ex: &Ex, arg: &Expr) -> Result<Option<Expr>, EngineError> {
    if !free_names(arg).is_empty() {
        return Ok(None);
    }
    let negative = numeric_value(arg).is_some_and(|v| v.numer().sign() == Sign::Minus);
    if !contains_sym(arg, "i") && !negative {
        return Ok(None);
    }
    split_ex(ex, Some(has_opaque_phase))
}

/// Rewrites the inverse trigonometric call `call(arg)` when `arg` is a constant (no free
/// variable) whose value has a closed form the split can spell: a real rational beyond ±1 for
/// `asin`/`acos` (see [`real_inverse`]), or a pure imaginary `b*i` with `b` an exact nonzero
/// rational (see [`imaginary_inverse`]). Anything else — a real `atan` argument, a rational of
/// absolute value at most 1, an `atan` on its branch cut, a general complex number, a symbol —
/// stays as typed.
fn inverse(call: Inverse, arg: &Expr, ctx: &Context) -> Result<Option<Expr>, EngineError> {
    if !free_names(arg).is_empty() {
        return Ok(None);
    }
    if let Some(form) = real_inverse(call, arg, ctx)? {
        return Ok(Some(form));
    }
    imaginary_inverse(call, arg, ctx)
}

/// The closed form of an `asin`/`acos` call on the real rational `c` of `arg` with `|c| > 1`,
/// built from the positive `L = ln(|c| + sqrt(c^2 - 1))`: `asin(c) = pi/2 - L*i` above one and
/// `-pi/2 + L*i` below, `acos(c) = L*i` above one and `pi - L*i` below. `None` for `atan` — a
/// real argument has a real value — and for `|c| <= 1`, where the value is real.
fn real_inverse(call: Inverse, arg: &Expr, ctx: &Context) -> Result<Option<Expr>, EngineError> {
    if call == Inverse::Atan {
        return Ok(None);
    }
    let Some(c) = numeric_value(arg) else {
        return Ok(None);
    };
    if magnitude_vs_one(&c) != Ordering::Greater {
        return Ok(None);
    }
    let c_ex = to_ex_unscaled(ctx, arg)?;
    let abs_c = if c.numer().sign() == Sign::Minus {
        -&c_ex
    } else {
        c_ex
    };
    let im = inverse_hyperbolic_i(&abs_c, &-ctx.one(), ctx);
    let form = match (call, c.numer().sign()) {
        (Inverse::Asin, Sign::Plus) => &pi_half(ctx) - &im,
        (Inverse::Asin, Sign::Minus) => -&pi_half(ctx) + &im,
        (Inverse::Acos, Sign::Plus) => im,
        (Inverse::Acos, Sign::Minus) => &ctx.pi() - &im,
        _ => return Ok(None),
    };
    Ok(Some(from_ex(&form)?))
}

/// The closed form of an `asin`/`acos`/`atan` call on a pure imaginary `b*i`, read off the
/// parts of `arg`'s value: `asin(b*i) = ln(b + sqrt(b^2 + 1))*i` — the inverse hyperbolic sine
/// of `b`, also for a negative `b` — `acos(b*i) = pi/2 - ln(b + sqrt(b^2 + 1))*i`, and
/// `atan(b*i) = ln((1 + b)/(1 - b))/2*i` inside the unit disc. `None` when `arg` is not a pure
/// imaginary rational, and for `atan` at `|b| >= 1`, where the value on the branch cut is a
/// convention the engine does not decide.
fn imaginary_inverse(
    call: Inverse,
    arg: &Expr,
    ctx: &Context,
) -> Result<Option<Expr>, EngineError> {
    let Some(parts) = real_imag_parts(&to_ex_unscaled(ctx, arg)?)? else {
        return Ok(None);
    };
    if parts.re.is_zero() != Some(true) {
        return Ok(None);
    }
    let Some(b) = numeric_value(&parts.im_expr) else {
        return Ok(None);
    };
    if b.numer().sign() == Sign::NoSign {
        return Ok(None);
    }
    if call == Inverse::Atan && magnitude_vs_one(&b) != Ordering::Less {
        return Ok(None);
    }
    let b_ex = parts.im;
    let form = match call {
        Inverse::Asin | Inverse::Acos => {
            let im = inverse_hyperbolic_i(&b_ex, &ctx.one(), ctx);
            if call == Inverse::Asin {
                im
            } else {
                &pi_half(ctx) - &im
            }
        }
        Inverse::Atan => {
            // `atan` is odd: a negative `b` negates the form of `|b|`, whose quotient is above
            // one, so no logarithm of a fraction is left in the result.
            let negative = b.numer().sign() == Sign::Minus;
            let abs_b = if negative { -&b_ex } else { b_ex };
            let ratio = &(&ctx.one() + &abs_b) / &(&ctx.one() - &abs_b);
            let form = &(&ratio.ln() / &ctx.int(2)) * &ctx.i_unit();
            if negative { -&form } else { form }
        }
    };
    Ok(Some(from_ex(&form)?))
}

/// `|v|` against 1, compared on the numerator's and denominator's magnitudes.
fn magnitude_vs_one(v: &BigRational) -> Ordering {
    v.numer().magnitude().cmp(v.denom().magnitude())
}

/// `L*i` from `L = ln(x + sqrt(x^2 + d))` with `d = +1` or `-1`: the inverse hyperbolic sine of
/// a real `x` (`d = +1`, also for a negative `x`) or the inverse hyperbolic cosine of a real
/// `|x| >= 1` (`d = -1`), times `i` — the imaginary term the closed forms of `asin`/`acos` are
/// built from (see [`real_inverse`] and [`imaginary_inverse`]).
fn inverse_hyperbolic_i(x: &Ex, d: &Ex, ctx: &Context) -> Ex {
    let l = (x + &(x * x + d).sqrt()).ln();
    &l * &ctx.i_unit()
}

/// `pi/2` — the real part the closed forms of `asin`/`acos` combine the imaginary term with.
fn pi_half(ctx: &Context) -> Ex {
    &ctx.pi() / &ctx.int(2)
}

/// Rewrites the power `node` = `base^exp` with value `ex` — `exp = None` is the `sqrt` form,
/// read as `1/2` — when it is a power of constants whose base holds `i` and whose exponent is
/// not an integer: a real exponent splits the value directly (`sqrt(i)` → `sqrt(2)/2 +
/// sqrt(2)/2*i`), an exponent that holds `i` goes through `z^w = exp(w*ln(z))` (`i^i` →
/// `e^(-pi/2)`). A real base with a complex exponent (`2^(1+i)`) is not a target.
fn power(
    node: &Expr,
    ex: &Ex,
    base: &Expr,
    exp: Option<&Expr>,
    ctx: &Context,
) -> Result<Option<Expr>, EngineError> {
    if !free_names(node).is_empty() || !contains_sym(base, "i") {
        return Ok(None);
    }
    let Some(exp) = exp else {
        return split_ex(ex, None);
    };
    if numeric_value(exp).is_some_and(|v| v.is_integer()) {
        return Ok(None); // an integer power is evaluated elsewhere
    }
    if !contains_sym(exp, "i") {
        return split_ex(ex, None);
    }
    let z = to_ex_unscaled(ctx, base)?;
    let w = to_ex_unscaled(ctx, exp)?;
    split_ex(&(&w * &z.ln()).exp().simplify(), None)
}

/// The symplex value `ex` as `re + im*i` when its parts are determined (see
/// [`real_imag_parts`]) and `refuse` accepts both parts; `None` leaves the call as typed.
fn split_ex(ex: &Ex, refuse: Option<fn(&Expr) -> bool>) -> Result<Option<Expr>, EngineError> {
    let Some(parts) = real_imag_parts(ex)? else {
        return Ok(None);
    };
    if refuse.is_some_and(|refuse| refuse(&parts.re_expr) || refuse(&parts.im_expr)) {
        return Ok(None);
    }
    Ok(Some(rectangular_sum(&parts)))
}

/// Whether `base` is Euler's number `e`, so the power `e^w` reads as `exp(w)`.
fn is_euler(base: &Expr) -> bool {
    matches!(base, Expr::Sym(name) if name.as_str() == "e")
}

/// Whether `expr` holds a `sin` or `cos` call anywhere below.
fn has_trig_call(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) => matches!(name.as_str(), "sin" | "cos"),
        Expr::Node(_, children) => children.iter().any(has_trig_call),
        _ => false,
    }
}

/// Whether `expr` holds a call the split cannot spell exactly: a complex-part call (see
/// [`has_part_call`]) or an opaque argument (`arg`, `Atan2`/`atan2`).
fn has_opaque_phase(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) => {
            has_part_call(expr) || matches!(name.as_str(), "arg" | "Atan2" | "atan2")
        }
        Expr::Node(Head::Opaque(name), _) => name == "arg",
        Expr::Node(_, children) => children.iter().any(has_opaque_phase),
        _ => false,
    }
}
