//! The rectangular form of complex quotients and of `abs` of a complex expression: a quotient
//! (or a negative integer power) whose denominator contains the imaginary unit `i` and is not
//! provably real becomes `re + im*i`, and `abs` of such an expression becomes
//! `sqrt(re^2 + im^2)`, so no complex denominator is left.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{add, int, mul, pow, sym};
use acas_expr::{Expr, Head};
use num_bigint::Sign;
use symplex::context::Context;
use symplex::prelude::Ex;

use crate::context::{declared_context, free_names, from_ex};
use crate::present::contains_sym;
use crate::to_tree;

/// Rewrites `expr` bottom-up: every quotient (or negative integer power) whose denominator
/// contains `i` and is not provably real becomes `re + im*i`, and every `abs` of such an
/// expression becomes `sqrt(re^2 + im^2)`. An expression without `i` is returned unchanged.
pub(crate) fn rectangular(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    if !contains_sym(expr, "i") {
        return Ok(expr.clone());
    }
    let ctx = declared_context(expr, settings)?;
    walk(expr, &ctx)
}

/// Walks `expr` bottom-up (children first), rewriting every target node (see [`target`]).
fn walk(expr: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    match expr {
        Expr::Node(head, children) => {
            let children = children
                .iter()
                .map(|child| walk(child, ctx))
                .collect::<Result<Vec<_>, EngineError>>()?;
            rewrite(&Expr::Node(head.clone(), children), ctx)
        }
        leaf => Ok(leaf.clone()),
    }
}

/// What a node is rewritten as: a quotient (or a negative integer power) as its rectangular form,
/// an `abs` as the root of a sum of squares.
enum Target {
    Quotient,
    Abs,
}

/// Rewrites one walked node when it is a target (see [`target`]); any other node is returned
/// unchanged.
fn rewrite(node: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    match target(node) {
        Some(Target::Quotient) => quotient(node, ctx),
        Some(Target::Abs) => abs_rectangular(node, ctx),
        None => Ok(node.clone()),
    }
}

/// The rewrite target of `node`, if any: a `Div` whose denominator contains `i`, a `Pow` with a
/// negative integer exponent whose base contains `i`, or a one-argument `abs` whose argument
/// contains `i`.
fn target(node: &Expr) -> Option<Target> {
    match node {
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [_, denom] if contains_sym(denom, "i") => Some(Target::Quotient),
            _ => None,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] if contains_sym(base, "i") && is_negative_integer(exp) => {
                Some(Target::Quotient)
            }
            _ => None,
        },
        Expr::Node(Head::Fn(name), children) => match children.as_slice() {
            [arg] if name.as_str() == "abs" && contains_sym(arg, "i") => Some(Target::Abs),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `exp` is a negative integer literal: an `Int` below zero, or a `Neg` around a
/// positive integer.
fn is_negative_integer(exp: &Expr) -> bool {
    positive_exponent(exp).is_some()
}

/// The positive exponent `-exp` of a negative integer exponent `exp`; `None` for anything else.
fn positive_exponent(exp: &Expr) -> Option<Expr> {
    match exp {
        Expr::Int(n) if n.sign() == Sign::Minus => Some(Expr::Int(-n)),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [Expr::Int(n)] if n.sign() == Sign::Plus => Some(Expr::Int(n.clone())),
            _ => None,
        },
        _ => None,
    }
}

/// The `(numerator, denominator)` of a quotient target: a `Div` as its two children, a negative
/// integer power `b^e` as `1 / b^(-e)`.
fn quotient_parts(node: &Expr) -> Option<(Expr, Expr)> {
    match node {
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [numer, denom] => Some((numer.clone(), denom.clone())),
            _ => None,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] => positive_exponent(exp).map(|e| (int(1), pow(base.clone(), e))),
            _ => None,
        },
        _ => None,
    }
}

/// The rectangular form `re + im*i` of a quotient target `node`. The node is converted in `ctx`
/// without the trig degree scaling (the calling pass applies it once), split into its real and
/// imaginary parts, and each part simplified. A denominator that is provably real leaves the
/// node alone; a part that still holds a complex-part call (a variable that is not real) falls
/// back to the conjugate rationalization `(n*conj(d))/(d*conj(d))` when the denominator is a
/// number, and leaves the node alone otherwise.
fn quotient(node: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    let Some((numer, denom)) = quotient_parts(node) else {
        return Ok(node.clone());
    };
    let denom_ex = to_ex_unscaled(ctx, &denom)?;
    if denom_ex.is_real_valued() == Some(true) {
        return Ok(node.clone());
    }
    let ex = to_ex_unscaled(ctx, node)?;
    let (re, im) = ex.as_real_imag();
    let re = re.simplify();
    let im = im.simplify();
    let re_expr = from_ex(&re)?;
    let im_expr = from_ex(&im)?;
    if has_part_call(&re_expr) || has_part_call(&im_expr) {
        if free_names(&denom).is_empty() {
            let numer_ex = to_ex_unscaled(ctx, &numer)?;
            let conj = denom_ex.conjugate();
            let top = (&numer_ex * &conj).expand();
            let bottom = (&denom_ex * &conj).simplify();
            return from_ex(&(&top / &bottom));
        }
        return Ok(node.clone());
    }
    let re_zero = re.is_zero() == Some(true);
    let im_zero = im.is_zero() == Some(true);
    Ok(match (re_zero, im_zero) {
        (true, true) => int(0),
        (true, false) => mul(vec![im_expr, sym("i")]),
        (false, true) => re_expr,
        (false, false) => add(vec![re_expr, mul(vec![im_expr, sym("i")])]),
    })
}

/// `sqrt(re^2 + im^2)` of an `abs` node whose argument contains `i` and is not provably real:
/// the argument converted in `ctx` without the trig degree scaling, split into its parts, each
/// part simplified. A part that still holds a complex-part call leaves the node unchanged.
fn abs_rectangular(node: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    let Expr::Node(_, children) = node else {
        return Ok(node.clone());
    };
    let [arg] = children.as_slice() else {
        return Ok(node.clone());
    };
    let arg_ex = to_ex_unscaled(ctx, arg)?;
    if arg_ex.is_real_valued() == Some(true) {
        return Ok(node.clone());
    }
    let (re, im) = arg_ex.as_real_imag();
    let re = re.simplify();
    let im = im.simplify();
    let re_expr = from_ex(&re)?;
    let im_expr = from_ex(&im)?;
    if has_part_call(&re_expr) || has_part_call(&im_expr) {
        return Ok(node.clone());
    }
    let sum = &(&re * &re) + &(&im * &im);
    from_ex(&sum.sqrt().simplify())
}

/// Whether `expr` contains a call of one of the complex-part function names `re`, `im`,
/// `conj`, `phase` — a real/imaginary part that is not determined.
fn has_part_call(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), _) => matches!(name.as_str(), "re" | "im" | "conj" | "phase"),
        Expr::Node(_, children) => children.iter().any(has_part_call),
        _ => false,
    }
}

/// A symplex value in `ctx` from `expr`'s tree, without the trig degree scaling.
fn to_ex_unscaled(ctx: &Context, expr: &Expr) -> Result<Ex, EngineError> {
    Ok(ctx.from_tree(&to_tree(expr)?))
}
