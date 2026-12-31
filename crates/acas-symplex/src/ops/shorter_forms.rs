//! The optional Simplify passes that trade a form for a shorter equal one.
//!
//! [`shorter_forms`] runs two rewrites on the symplex value, each substituting in the value,
//! simplifying, and keeping the result only when it has strictly fewer operations than the
//! value it started from:
//!
//! - Constant inverse functions: when the value holds both an `asin` or `acos` of a real
//!   constant `c` with `|c| < 1` and an `atan` of a constant, `asin(c)` is rewritten as
//!   `atan(c/sqrt(1 - c^2))` and `acos(c)` as `pi/2 - atan(c/sqrt(1 - c^2))` — the forms
//!   symplex folds with a matching `atan` (`asin(sqrt(3)/3) + atan(sqrt(2))` is `pi/2`,
//!   which symplex already knows for `atan(1/sqrt(2)) + atan(sqrt(2))`).
//! - Sign and absolute value: when the value holds both `sign(u)` and `abs(u)` of the same
//!   real `u`, `sign(u)` is rewritten as `abs(u)/u` (`sign(x)/abs(x)` is `1/x`).
//!
//! [`applies`] tells from the input alone whether there is a call to look for.

use acas_expr::build::{add, div, func, int, neg, pow, sym};
use acas_expr::{Expr, Head, substitute};
use symplex::context::Context;
use symplex::prelude::Ex;
use symplex::tree::ExprTree;

use crate::context::{free_names, from_ex, to_ex};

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
    /// Collects the calls of `expr` into the scan, children first.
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

/// Rewrites `ex` to a shorter equal form when one of the two passes applies, and returns the
/// shortened value; `None` when neither applies or neither shortens the value.
pub(crate) fn shorter_forms(ex: &Ex, ctx: &Context) -> Option<Ex> {
    let tree = from_ex(ex).ok()?;
    let mut scan = Scan::default();
    scan.walk(&tree);
    let mut pairs: Vec<(Expr, Expr)> = Vec::new();
    // Constant inverse functions: an asin/acos of a real constant c with |c| < 1, with an atan
    // of a constant present, becomes an atan symplex folds with it.
    if scan.constant_atan {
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
    }
    // Sign and absolute value: sign(u) with abs(u) of the same real u becomes abs(u)/u.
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
    if pairs.is_empty() {
        return None;
    }
    let Ok(substituted) = to_ex(ctx, &substitute(&tree, &pairs)) else {
        return None;
    };
    let simplified = substituted.simplify();
    (simplified.count_ops() < ex.count_ops()).then_some(simplified)
}

/// Whether `|c| < 1` is proved for the constant `c`: `c` is real and the evaluated comparison
/// of its absolute value with 1 is true.
fn abs_below_one(c: &Ex, ctx: &Context) -> bool {
    if c.is_real() != Some(true) {
        return false;
    }
    let comparison = c.abs().lt(&ctx.int(1)).eval();
    matches!(comparison.to_tree(), ExprTree::BoolTrue)
}
