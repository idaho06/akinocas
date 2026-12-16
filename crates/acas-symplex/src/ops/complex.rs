//! The rectangular form of complex quotients and of `abs` of a complex expression: a quotient
//! (or a negative integer power) whose denominator contains the imaginary unit `i` and is not
//! provably real becomes `re + im*i`, and `abs` of such an expression becomes
//! `sqrt(re^2 + im^2)`, so no complex denominator is left.

use acas_engine::{EngineError, EvalSettings};
use acas_expr::build::{add, int, mul, pow, sym};
use acas_expr::names::COMPLEX_PART_FUNCTIONS;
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

/// What a node is rewritten as, with the arguments the rewrite needs: a quotient (or a negative
/// integer power) as its `(numerator, denominator)`, an `abs` as its single argument.
enum Target {
    Quotient(Expr, Expr),
    Abs(Expr),
}

/// Rewrites one walked node when it is a target (see [`target`]); any other node is returned
/// unchanged.
fn rewrite(node: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    match target(node) {
        Some(Target::Quotient(numer, denom)) => quotient(node, &numer, &denom, ctx),
        Some(Target::Abs(arg)) => abs_rectangular(node, &arg, ctx),
        None => Ok(node.clone()),
    }
}

/// The rewrite target of `node`, if any: a `Div` whose denominator contains `i`, a `Pow` with a
/// negative integer exponent whose base contains `i` (read as `1 / base^(-exp)`), or a
/// one-argument `abs` whose argument contains `i`.
fn target(node: &Expr) -> Option<Target> {
    match node {
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [numer, denom] if contains_sym(denom, "i") => {
                Some(Target::Quotient(numer.clone(), denom.clone()))
            }
            _ => None,
        },
        Expr::Node(Head::Pow, children) => match children.as_slice() {
            [base, exp] if contains_sym(base, "i") => {
                positive_exponent(exp).map(|e| Target::Quotient(int(1), pow(base.clone(), e)))
            }
            _ => None,
        },
        Expr::Node(Head::Fn(name), children) => match children.as_slice() {
            [arg] if name.as_str() == "abs" && contains_sym(arg, "i") => {
                Some(Target::Abs(arg.clone()))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The positive exponent `-exp` of a negative integer exponent `exp` — an `Int` below zero or
/// a `Neg` around a positive integer — or `None` for anything else.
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

/// The simplified real and imaginary parts of a value, as symplex values and as ASTs.
pub(crate) struct Parts {
    /// The real part as a symplex value.
    pub(crate) re: Ex,
    /// The imaginary part as a symplex value.
    pub(crate) im: Ex,
    /// The real part as an AST.
    pub(crate) re_expr: Expr,
    /// The imaginary part as an AST.
    pub(crate) im_expr: Expr,
}

/// The simplified real and imaginary parts of `ex`, each also converted back to an AST;
/// `None` when a part still holds a complex-part call, i.e. a variable that is not real.
pub(crate) fn real_imag_parts(ex: &Ex) -> Result<Option<Parts>, EngineError> {
    let (re, im) = ex.as_real_imag();
    let re = re.simplify();
    let im = im.simplify();
    let re_expr = from_ex(&re)?;
    let im_expr = from_ex(&im)?;
    if has_part_call(&re_expr) || has_part_call(&im_expr) {
        return Ok(None);
    }
    Ok(Some(Parts {
        re,
        im,
        re_expr,
        im_expr,
    }))
}

/// The rectangular form `re + im*i` of a quotient target. The node is converted in `ctx`
/// without the trig degree scaling (the calling pass applies it once) and split into its
/// parts (see [`real_imag_parts`]). A denominator that is provably real leaves the node
/// alone; a part that still holds a complex-part call falls back to the conjugate
/// rationalization `(n*conj(d))/(d*conj(d))` when the denominator is a number, and leaves the
/// node alone otherwise.
fn quotient(node: &Expr, numer: &Expr, denom: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    let denom_ex = to_ex_unscaled(ctx, denom)?;
    if denom_ex.is_real_valued() == Some(true) {
        return Ok(node.clone());
    }
    let Some(parts) = real_imag_parts(&to_ex_unscaled(ctx, node)?)? else {
        if free_names(denom).is_empty() {
            let numer_ex = to_ex_unscaled(ctx, numer)?;
            let conj = denom_ex.conjugate();
            let top = (&numer_ex * &conj).expand();
            let bottom = (&denom_ex * &conj).simplify();
            return from_ex(&(&top / &bottom));
        }
        return Ok(node.clone());
    };
    Ok(rectangular_sum(&parts))
}

/// The AST of `re + im*i` from `parts`, dropping a zero part.
pub(crate) fn rectangular_sum(parts: &Parts) -> Expr {
    let re_zero = parts.re.is_zero() == Some(true);
    let im_zero = parts.im.is_zero() == Some(true);
    match (re_zero, im_zero) {
        (true, true) => int(0),
        (true, false) => im_term(&parts.im_expr),
        (false, true) => parts.re_expr.clone(),
        (false, false) => add(vec![parts.re_expr.clone(), im_term(&parts.im_expr)]),
    }
}

/// The AST of the imaginary term `im*i`.
fn im_term(im_expr: &Expr) -> Expr {
    mul(vec![im_expr.clone(), sym("i")])
}

/// `sqrt(re^2 + im^2)` of an `abs` target: the argument converted in `ctx` without the trig
/// degree scaling and split into its parts (see [`real_imag_parts`]). A provably real
/// argument, or a part that still holds a complex-part call, leaves the node unchanged.
fn abs_rectangular(node: &Expr, arg: &Expr, ctx: &Context) -> Result<Expr, EngineError> {
    let arg_ex = to_ex_unscaled(ctx, arg)?;
    if arg_ex.is_real_valued() == Some(true) {
        return Ok(node.clone());
    }
    let Some(parts) = real_imag_parts(&arg_ex)? else {
        return Ok(node.clone());
    };
    let sum = &(&parts.re * &parts.re) + &(&parts.im * &parts.im);
    from_ex(&sum.sqrt().simplify())
}

/// Whether `expr` contains a call of one of the complex-part functions
/// ([`COMPLEX_PART_FUNCTIONS`]) anywhere below, inside a function argument included — a
/// real/imaginary part that is not determined.
pub(crate) fn has_part_call(expr: &Expr) -> bool {
    match expr {
        Expr::Node(Head::Fn(name), children) => {
            COMPLEX_PART_FUNCTIONS.contains(&name.as_str()) || children.iter().any(has_part_call)
        }
        Expr::Node(_, children) => children.iter().any(has_part_call),
        _ => false,
    }
}

/// A symplex value in `ctx` from `expr`'s tree, without the trig degree scaling.
pub(crate) fn to_ex_unscaled(ctx: &Context, expr: &Expr) -> Result<Ex, EngineError> {
    Ok(ctx.from_tree(&to_tree(expr)?))
}
