//! Passes that trade a form for a shorter equal one. The optional Simplify passes write an
//! `asin`/`acos` of a constant against a matching `atan`, and `sign(u)` against `abs(u)` of the
//! same real `u`; [`applies`] tells from the input alone whether there is a call to look for.
//! [`presented_root`] serves the roots of an equation.

use acas_engine::EngineError;
use acas_expr::build::{add, div, func, int, neg, pow, sym};
use acas_expr::{Expr, Head, substitute};
use symplex::context::Context;
use symplex::prelude::Ex;
use symplex::tree::ExprTree;

use super::log_constants::present_value;
use crate::context::{free_names, from_ex, new_context, to_ex};

/// The calls each rewrite looks for, collected in one walk over the tree.
#[derive(Default)]
struct Scan {
    /// The `(name, argument)` of every `asin`/`acos` call.
    inverse: Vec<(&'static str, Expr)>,
    /// Whether an `atan` call has an argument with no free variable.
    constant_atan: bool,
    /// The argument of every `sign` call.
    sign: Vec<Expr>,
    /// The argument of every `abs` call.
    abs: Vec<Expr>,
}

impl Scan {
    /// Collects the calls of `expr` into the scan, the node before its children.
    fn walk(&mut self, expr: &Expr) {
        if let Expr::Node(Head::Fn(name), args) = expr
            && let [arg] = args.as_slice()
        {
            match name.as_str() {
                "asin" => self.inverse.push(("asin", arg.clone())),
                "acos" => self.inverse.push(("acos", arg.clone())),
                "atan" => {
                    if free_names(arg).is_empty() {
                        self.constant_atan = true;
                    }
                }
                "sign" => self.sign.push(arg.clone()),
                "abs" => self.abs.push(arg.clone()),
                _ => {}
            }
        }
        if let Expr::Node(_, children) = expr {
            for child in children {
                self.walk(child);
            }
        }
    }
}

/// Whether `expr` holds an `asin`, `acos` or `sign` call, without which neither rewrite applies.
pub(crate) fn applies(expr: &Expr) -> bool {
    expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _)
            if matches!(name.as_str(), "asin" | "acos" | "sign"))
    })
}

/// The substitution pairs of the constant-inverse-function rewrite: an `asin`/`acos` of a real
/// constant `c` with `|c| < 1`, with an `atan` of a constant present, becomes the `atan` form
/// symplex folds with it — `asin(c)` as `atan(c/sqrt(1 - c^2))`, `acos(c)` as
/// `pi/2 - atan(c/sqrt(1 - c^2))`.
fn inverse_pairs(scan: &Scan, ctx: &Context) -> Vec<(Expr, Expr)> {
    let mut pairs = Vec::new();
    if !scan.constant_atan {
        return pairs;
    }
    for (name, arg) in &scan.inverse {
        if !free_names(arg).is_empty() {
            continue;
        }
        let Ok(c) = to_ex(ctx, arg) else {
            continue;
        };
        if !abs_below_one(&c, ctx) {
            continue;
        }
        let root = func(
            "sqrt",
            vec![add(vec![int(1), neg(pow(arg.clone(), int(2)))])],
        );
        let shifted = func("atan", vec![div(arg.clone(), root)]);
        let replacement = if *name == "asin" {
            shifted
        } else {
            add(vec![div(sym("pi"), int(2)), neg(shifted)])
        };
        pairs.push((func(name, vec![arg.clone()]), replacement));
    }
    pairs
}

/// The substitution pairs of the sign-absolute-value rewrite: `sign(u)` with `abs(u)` of the
/// same real `u` becomes `abs(u)/u`.
fn sign_pairs(scan: &Scan, ctx: &Context) -> Vec<(Expr, Expr)> {
    let mut pairs = Vec::new();
    for arg in &scan.sign {
        if !scan.abs.contains(arg) {
            continue;
        }
        let Ok(u) = to_ex(ctx, arg) else {
            continue;
        };
        if u.is_real() != Some(true) {
            continue;
        }
        pairs.push((
            func("sign", vec![arg.clone()]),
            div(func("abs", vec![arg.clone()]), arg.clone()),
        ));
    }
    pairs
}

/// Rewrites `ex` to a shorter equal form when one of the two passes applies, and returns the
/// shortened value; `None` when neither applies or neither shortens the value.
pub(crate) fn shorter_forms(ex: &Ex, ctx: &Context) -> Option<Ex> {
    let tree = from_ex(ex).ok()?;
    let mut scan = Scan::default();
    scan.walk(&tree);
    let mut pairs = inverse_pairs(&scan, ctx);
    pairs.extend(sign_pairs(&scan, ctx));
    if pairs.is_empty() {
        return None;
    }
    let Ok(substituted) = to_ex(ctx, &substitute(&tree, &pairs)) else {
        return None;
    };
    let simplified = substituted.simplify();
    (simplified.count_ops() < ex.count_ops()).then_some(simplified)
}

/// A root or an interval end converted back and presented, with the logarithms that cancel taken
/// out: `sqrt(64*ln(2)/ln(2))/2` is `4`. The roots of an equation in an exponent hold such
/// quotients.
pub(crate) fn presented_root(value: &Ex) -> Result<Expr, EngineError> {
    Ok(cancelled_logarithms(present_value(from_ex(value)?)))
}

/// A presented constant `value` rebuilt in symplex, which cancels equal factors without merging
/// logarithms; the rebuilt form is kept only when it holds fewer of them, and any other value as
/// it is. A value with a symbol is left alone: its form can carry a condition of the root.
fn cancelled_logarithms(value: Expr) -> Expr {
    if calls(&value, "ln") == 0 || !free_names(&value).is_empty() {
        return value;
    }
    let ctx = new_context();
    match to_ex(&ctx, &value).and_then(|ex| from_ex(&ex)) {
        Ok(rebuilt) => {
            let rebuilt = present_value(rebuilt);
            if calls(&rebuilt, "ln") < calls(&value, "ln") {
                rebuilt
            } else {
                value
            }
        }
        Err(_) => value,
    }
}

/// The number of calls of the function `name` in `expr`.
pub(crate) fn calls(expr: &Expr, name: &str) -> usize {
    let Expr::Node(head, children) = expr else {
        return 0;
    };
    let own = usize::from(matches!(head, Head::Fn(found) if found.as_str() == name));
    own + children
        .iter()
        .map(|child| calls(child, name))
        .sum::<usize>()
}

/// Whether `|c| < 1` is proved for the constant `c`: `c` is real and the evaluated comparison
/// of its absolute value with 1 is true.
fn abs_below_one(c: &Ex, ctx: &Context) -> bool {
    if c.is_real() != Some(true) {
        return false;
    }
    let comparison = c.abs().lt(&ctx.int(1)).eval();
    matches!(comparison.to_tree(), Ok(ExprTree::BoolTrue))
}
