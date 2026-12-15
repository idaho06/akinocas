//! The Trigonometry Expand step of Simplify: trigonometric functions expanded all the way to
//! sines and cosines of single symbols.
//!
//! symplex's `expand_trig()` is one shallow pass: it opens a sum or an integer multiple of at
//! most 20 once, but it leaves the parity of what it creates (`cos(-y)` out of `sin(x - y)`),
//! leaves constants (`cos(pi/6)` out of `sin(x + pi/6)`), does not recurse into the arguments it
//! creates (`sin(2*x + y)` keeps `cos(2*x)`), and does not touch `tan` or `cot` at all. This
//! module runs that pass to a fixed point, with a pass on our AST before and after each
//! symplex pass: `tan` and `cot` of a sum or an integer multiple become quotients of `sin`
//! and `cos` (which `expand_trig` then opens), parity is folded (`sin(-a)` is `-sin(a)`), and
//! a trig call of a number (`cos(pi/6)`) is replaced by its value. Its invariants: it never
//! fails — on a conversion error it keeps the last good value; it never calls `simplify()` on
//! the whole expansion, which would collect `2*sin(x)*cos(x)` back into `sin(2*x)`; and it
//! stops at a fixed point, after at most [`MAX_ROUNDS`] rounds, keeping the previous round's
//! value when a round would blow the tree up (see [`MAX_GROWTH`] and [`MIN_GROWTH_NODES`]).
//!
//! The module also holds the half-turn reduction Simplify runs before the Trigonometry step
//! (see [`reduce_half_turns`]): an integer multiple of pi inside the argument of `sin`, `cos`,
//! `tan` or `cot` is removed there — odd multiples negate `sin` and `cos`, `tan` and `cot` are
//! pi-periodic. symplex reduces only some of those shapes (`sin(x + pi)` stays), and in degree
//! mode the argument arrives factored as `pi*(x + 180)/180` with the half turn as a plain number
//! in the sum, so the reduction reads both shapes.
//!
//! The module also holds the evaluation Simplify runs right after that reduction (see
//! [`evaluate_special_angles`]): an angle function of a rational multiple of pi whose reduced
//! denominator is one of [`SPECIAL_DENOMINATORS`] is written in radicals, in every Trigonometry
//! mode and inside the Expand step's own fold.

use acas_expr::build::{add, div, func, mul, neg};
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};
use num_rational::BigRational;
use symplex::context::Context;
use symplex::prelude::Ex;

use crate::context::{free_names, from_ex};
use crate::ops::simplify::{numeric_value, rational_literal};
use crate::{from_tree, to_tree};

/// The most rounds of the fixed point: one round opens every sum and integer multiple the
/// previous round left inside a trig argument, so a handful of rounds reaches the symbols.
const MAX_ROUNDS: usize = 8;

/// A round that makes the tree more than this factor times the input's node count, and also
/// bigger than [`MIN_GROWTH_NODES`] nodes, is a blow-up: the previous round's value stands.
const MAX_GROWTH: usize = 16;

/// The node count a blow-up round must also exceed, so a legitimate expansion of a small input
/// (the De Moivre form of `sin(20*x)` has a hundred nodes) is not mistaken for one.
const MIN_GROWTH_NODES: usize = 400;

/// Expands `ex` to sines and cosines of single symbols. Each round rewrites `tan`/`cot` of a
/// sum or an integer multiple into a quotient of `sin` and `cos` on the AST, runs one symplex
/// `expand_trig()` pass, then folds parity and the trig functions of numbers on the AST again;
/// the loop stops when a round leaves the tree unchanged. Never fails: on a conversion error
/// the last good value is returned.
pub(crate) fn expand(ctx: &Context, ex: &Ex) -> Ex {
    let Some(input_tree) = from_ex(ex).ok() else {
        return ex.clone();
    };
    let input_nodes = count_nodes(&input_tree);
    let mut current = ex.clone();
    for _ in 0..MAX_ROUNDS {
        let Some(tree) = from_ex(&current).ok() else {
            break;
        };
        let Some(next) = round(ctx, &tree) else {
            break;
        };
        let nodes = count_nodes(&next);
        if nodes > MAX_GROWTH * input_nodes && nodes > MIN_GROWTH_NODES {
            break;
        }
        if next == tree {
            break;
        }
        match to_tree(&next) {
            Ok(converted) => current = ctx.from_tree(&converted),
            Err(_) => break,
        }
    }
    current
}

/// One round on the AST `tree`: the `tan`/`cot` rewrite, one symplex `expand_trig()` pass, then
/// the parity and constant fold. `None` when a conversion fails, so the caller keeps its last
/// good value. The way back to symplex goes through the plain tree conversion — `to_ex` would
/// apply the angle-unit conversion a second time.
fn round(ctx: &Context, tree: &Expr) -> Option<Expr> {
    let rewritten = rewrite_tan_cot(tree);
    let ex = ctx.from_tree(&to_tree(&rewritten).ok()?);
    let ex = ex.expand_trig();
    let tree = from_ex(&ex).ok()?;
    Some(fold(ctx, &tree))
}

/// Rebuilds `expr` bottom-up, handing each rebuilt node to `rewrite` and keeping the node when
/// `rewrite` returns `None`, so a nested call is rewritten too.
fn rewrite_bottom_up(expr: &Expr, rewrite: &impl Fn(&Expr) -> Option<Expr>) -> Expr {
    match expr {
        Expr::Node(head, children) => {
            let node = Expr::Node(
                head.clone(),
                children
                    .iter()
                    .map(|child| rewrite_bottom_up(child, rewrite))
                    .collect(),
            );
            rewrite(&node).unwrap_or(node)
        }
        leaf => leaf.clone(),
    }
}

/// Rewrites `ex` with `rewrite` on our AST and returns the rewritten value: `from_ex`, the
/// rewrite, then back through `to_tree` and `ctx.from_tree` (`to_ex` would apply the
/// angle-unit conversion a second time). `None` when the rewrite changed nothing or a
/// conversion fails.
fn rewrite_ex(ex: &Ex, ctx: &Context, rewrite: impl Fn(&Expr) -> Expr) -> Option<Ex> {
    let tree = from_ex(ex).ok()?;
    let rewritten = rewrite(&tree);
    if rewritten == tree {
        return None;
    }
    to_tree(&rewritten)
        .ok()
        .map(|converted| ctx.from_tree(&converted))
}

/// Rewrites `tan(a)` as `sin(a)/cos(a)` and `cot(a)` as `cos(a)/sin(a)` when `a` is a sum or an
/// integer multiple of absolute value at least 2 — the shapes `expand_trig` opens once the
/// quotient is there; `tan(x)`, `tan(x/2)` and `tan(n*x)` keep their form. Bottom-up, so a
/// `cot` that symplex carries as `1/tan(a)` loses its `tan` as well.
fn rewrite_tan_cot(expr: &Expr) -> Expr {
    match expr {
        Expr::Node(head, children) => {
            let node = Expr::Node(head.clone(), children.iter().map(rewrite_tan_cot).collect());
            if let Expr::Node(Head::Fn(name), args) = &node
                && let [arg] = args.as_slice()
                && expandable_argument(arg)
            {
                let sin = func("sin", vec![arg.clone()]);
                let cos = func("cos", vec![arg.clone()]);
                return match name.as_str() {
                    "tan" => div(sin, cos),
                    "cot" => div(cos, sin),
                    _ => node,
                };
            }
            node
        }
        leaf => leaf.clone(),
    }
}

/// Whether a `tan`/`cot` argument is worth opening: a sum, or a product with an integer
/// coefficient of absolute value at least 2 (`2*x`, `-3*(x+y)`). A lone symbol, a fraction
/// (`x/2`) and a symbolic multiple (`n*x`) are not.
fn expandable_argument(arg: &Expr) -> bool {
    match arg {
        Expr::Node(Head::Add, _) => true,
        Expr::Node(Head::Mul, factors) => factors.iter().any(integer_at_least_two),
        _ => false,
    }
}

/// Whether `factor` is an integer number of absolute value at least 2 (`2`, `-3`).
fn integer_at_least_two(factor: &Expr) -> bool {
    let Some(value) = numeric_value(factor) else {
        return false;
    };
    if !value.is_integer() {
        return false;
    }
    let n = value.numer();
    *n >= BigInt::from(2) || *n <= BigInt::from(-2)
}

/// Folds parity and the trig functions of numbers, bottom-up: a trig call with a negative
/// argument — a negation, or a product with a negative numeric coefficient — becomes the call
/// of the positive argument, negated for the odd functions (`sin(-a)` is `-sin(a)`, likewise
/// `tan`, `cot`, `csc`; `cos` and `sec` are even); and a trig call whose argument has no free
/// symbol, a number like `cos(pi/6)`, is replaced by its value.
fn fold(ctx: &Context, expr: &Expr) -> Expr {
    rewrite_bottom_up(expr, &|node| fold_call(ctx, node))
}

/// One node of [`fold`]: a trig call whose argument has no free symbol, a number like
/// `cos(pi/6)`, becomes its value — at a special angle the radical value (see
/// [`evaluated_call`]), otherwise the simplified value (see [`call_value`]); and a trig call of
/// a negative argument becomes the call of the positive argument, negated for the odd
/// functions.
fn fold_call(ctx: &Context, node: &Expr) -> Option<Expr> {
    if let Expr::Node(Head::Fn(name), args) = node
        && let [arg] = args.as_slice()
        && ANGLE_FUNCTIONS.contains(&name.as_str())
    {
        if free_names(arg).is_empty()
            && let Some(value) = evaluated_call(ctx, node).or_else(|| call_value(ctx, node))
        {
            return Some(value);
        }
        if let Some(positive) = negative_argument(arg) {
            let call = func(name.as_str(), vec![positive]);
            return Some(if odd_function(name.as_str()) {
                neg(call)
            } else {
                call
            });
        }
    }
    None
}

/// The argument without its sign when it is negative: `Neg[a]` gives `a`, and a product with a
/// negative numeric factor (`-1*y`, `-2*x`) gives the product with that factor made positive.
/// `None` when the argument is not negative.
fn negative_argument(arg: &Expr) -> Option<Expr> {
    if let Some(inner) = neg_child(arg) {
        return Some(inner.clone());
    }
    if let Expr::Node(Head::Mul, factors) = arg {
        for (i, factor) in factors.iter().enumerate() {
            if let Some(value) = numeric_value(factor)
                && value.numer().sign() == Sign::Minus
            {
                return Some(mul_with_factor(factors, i, rational_literal(&-value)));
            }
        }
    }
    None
}

/// Whether the angle function `name` is odd: `sin(-a) = -sin(a)`, and likewise `tan`, `cot` and
/// `csc`; `cos` and `sec` are even.
fn odd_function(name: &str) -> bool {
    matches!(name, "sin" | "tan" | "cot" | "csc")
}

/// The value of a trig call of a number: the call alone converted to symplex and simplified
/// there (`cos(pi/6)` gives `sqrt(3)/2`), back on the AST. `None` when a conversion fails.
fn call_value(ctx: &Context, call: &Expr) -> Option<Expr> {
    let tree = to_tree(call).ok()?;
    let value = ctx.from_tree(&tree).simplify();
    from_tree(&value.to_tree()).ok()
}

/// The number of nodes of the tree: every leaf and every node counts one.
fn count_nodes(expr: &Expr) -> usize {
    match expr {
        Expr::Node(_, children) => 1 + children.iter().map(count_nodes).sum::<usize>(),
        _ => 1,
    }
}

// ---------------------------------------------------------------- half-turn reduction

/// Reduces an integer multiple of pi inside a trig argument — `sin(x + pi)` is `-sin(x)`,
/// `cos(x + 2*pi)` is `cos(x)`, `tan(x + k*pi)` is `tan(x)` — and returns the reduced value, or
/// `None` when no call carries such a term or a conversion fails. The rewrite works on our
/// AST (see [`rewrite_ex`]).
pub(crate) fn reduce_half_turns(ex: &Ex, ctx: &Context) -> Option<Ex> {
    rewrite_ex(ex, ctx, reduce_shifts)
}

/// Rebuilds `expr` bottom-up with every reducible trig call reduced, so a nested call reduces
/// too (`cot(x + pi)` arrives as `tan(x + pi)^-1` and loses its shift through the `tan`).
fn reduce_shifts(expr: &Expr) -> Expr {
    rewrite_bottom_up(expr, &reduce_shift)
}

/// One node of [`reduce_shifts`]: a reducible trig call whose argument carries an integer
/// multiple of pi becomes the call of the argument without it, negated when the multiple is
/// odd and the function flips on an odd turn.
fn reduce_shift(node: &Expr) -> Option<Expr> {
    if let Expr::Node(Head::Fn(name), args) = node
        && let [arg] = args.as_slice()
        && reducible_call(name.as_str())
        && let Some((rest, k)) = half_turn_shift(arg)
    {
        let call = func(name.as_str(), vec![rest]);
        Some(if flips_on_odd_turn(name.as_str()) && k.bit(0) {
            neg(call)
        } else {
            call
        })
    } else {
        None
    }
}

/// Whether `name` is one of the four angle functions the reduction applies to.
fn reducible_call(name: &str) -> bool {
    matches!(name, "sin" | "cos" | "tan" | "cot")
}

/// Whether an odd half turn negates the angle function: `sin` and `cos` flip their sign, `tan`
/// and `cot` are pi-periodic.
fn flips_on_odd_turn(name: &str) -> bool {
    matches!(name, "sin" | "cos")
}

/// The argument without its integer multiple of pi, and that multiple `k`, when the argument of
/// a trig call carries one: a sum with such a term (`x + pi`, `x + y - 3*pi`), or a product of
/// numbers, one `pi` and a sum with a plain-number term — the degree-mode form
/// `pi*(x + 180)/180`, where the half turn sits in the sum as `180`. `None` when there is no
/// such term (`cos(x + pi/7)` keeps its `pi/7`).
fn half_turn_shift(arg: &Expr) -> Option<(Expr, BigInt)> {
    match arg {
        Expr::Node(Head::Add, terms) => sum_without_shift(terms, &one(), pi_multiple),
        Expr::Node(Head::Mul, factors) => {
            let mut scale = one();
            let mut pi = None;
            let mut sum = None;
            for (i, factor) in factors.iter().enumerate() {
                if let Some(value) = numeric_value(factor) {
                    scale *= value;
                } else if let Some(p) = pi_multiple(factor) {
                    if pi.replace(p).is_some() {
                        return None;
                    }
                } else if sum.is_none() && matches!(factor, Expr::Node(Head::Add, _)) {
                    sum = Some(i);
                } else {
                    return None;
                }
            }
            let sum = sum?;
            let Expr::Node(Head::Add, terms) = &factors[sum] else {
                return None;
            };
            let coeff = scale * pi?;
            let (rest, k) = sum_without_shift(terms, &coeff, numeric_value)?;
            Some((mul_with_factor(factors, sum, rest), k))
        }
        _ => None,
    }
}

/// The sum `terms` without its half-turn term, and that term's multiple `k` of pi: the first term
/// for which `coeff * read(term)` is a nonzero integer. `None` when the sum has fewer than two
/// terms or no term qualifies.
fn sum_without_shift(
    terms: &[Expr],
    coeff: &BigRational,
    read: impl Fn(&Expr) -> Option<BigRational>,
) -> Option<(Expr, BigInt)> {
    if terms.len() < 2 {
        return None;
    }
    let (index, k) = terms.iter().enumerate().find_map(|(i, term)| {
        let value = read(term)?;
        nonzero_integer(&(coeff * value)).map(|k| (i, k))
    })?;
    Some((add_without(terms, index), k))
}

/// The sum of `terms` without the term at `index`; one remaining term stands alone.
fn add_without(terms: &[Expr], index: usize) -> Expr {
    let mut rest = terms.to_vec();
    rest.remove(index);
    match rest.as_slice() {
        [single] => single.clone(),
        _ => add(rest),
    }
}

/// The product of `factors` with the factor at `index` replaced.
fn mul_with_factor(factors: &[Expr], index: usize, replacement: Expr) -> Expr {
    let mut factors = factors.to_vec();
    factors[index] = replacement;
    mul(factors)
}

/// The coefficient `k` when `term` is exactly `k*pi`: a `pi` leaf, possibly negated and
/// multiplied by number leaves (`pi`, `-pi`, `3*pi`, `pi/2`). `None` when the term has any other
/// factor — `pi*x` is not a multiple of pi.
fn pi_multiple(term: &Expr) -> Option<BigRational> {
    match term {
        _ if is_pi(term) => Some(one()),
        Expr::Node(Head::Neg, _) => neg_child(term).and_then(pi_multiple).map(|k| -k),
        Expr::Node(Head::Mul, factors) => {
            let mut k = one();
            let mut pi_seen = false;
            for factor in factors {
                if let Some(value) = numeric_value(factor) {
                    k *= value;
                } else if !pi_seen && is_pi(factor) {
                    pi_seen = true;
                } else {
                    return None;
                }
            }
            pi_seen.then_some(k)
        }
        _ => None,
    }
}

/// Whether `expr` is the `pi` constant, a `pi` leaf after `from_ex`.
fn is_pi(expr: &Expr) -> bool {
    matches!(expr, Expr::Sym(name) if name.as_str() == "pi")
}

/// The child of a unary `Neg` node, when `expr` is one.
fn neg_child(expr: &Expr) -> Option<&Expr> {
    if let Expr::Node(Head::Neg, children) = expr
        && let [child] = children.as_slice()
    {
        Some(child)
    } else {
        None
    }
}

/// The rational 1.
fn one() -> BigRational {
    BigRational::from_integer(BigInt::ONE)
}

/// The integer `k` when the rational `q` is a nonzero integer.
fn nonzero_integer(q: &BigRational) -> Option<BigInt> {
    if q.is_integer() && q.numer().sign() != Sign::NoSign {
        Some(q.numer().clone())
    } else {
        None
    }
}

// ---------------------------------------------------------------- special angles

/// The denominators at which Simplify writes the angle functions of a rational multiple of pi
/// in radicals: the set Derive evaluates, deliberately smaller than the set symplex's `eval`
/// knows.
const SPECIAL_DENOMINATORS: [i64; 4] = [5, 8, 10, 12];

/// Rewrites every angle-function call at a special angle to its radical value (see
/// [`evaluated_call`]), bottom-up, and returns the rewritten value, or `None` when no call was
/// evaluated or a conversion fails. The rewrite works on our AST (see [`rewrite_ex`]).
pub(crate) fn evaluate_special_angles(ex: &Ex, ctx: &Context) -> Option<Ex> {
    rewrite_ex(ex, ctx, |tree| evaluate_calls(ctx, tree))
}

/// Rebuilds `expr` bottom-up with every special-angle call replaced by its value, so a nested
/// call evaluates too (`x*sin(pi/12) + cos(pi/12)` loses both calls).
fn evaluate_calls(ctx: &Context, expr: &Expr) -> Expr {
    rewrite_bottom_up(expr, &|node| evaluated_call(ctx, node))
}

/// The radical value of one angle-function call at a special angle (see [`special_angle`]),
/// converted alone to symplex, evaluated and simplified there (`eval` writes these angles in
/// radicals and reduces the multiple, `sin(13*pi/12)` included), back on the AST. `None` when
/// `call` is not such a call, when a conversion fails, or when the evaluated result is still an
/// angle-function call of the same argument (see [`angle_call_of`]) — then the angle stays as
/// typed. `eval` is never called on a larger expression, only on the one call.
fn evaluated_call(ctx: &Context, call: &Expr) -> Option<Expr> {
    let arg = special_angle(call)?;
    let tree = to_tree(call).ok()?;
    let value = ctx.from_tree(&tree).eval().simplify();
    let value = from_tree(&value.to_tree()).ok()?;
    if angle_call_of(&value, arg) {
        return None;
    }
    Some(value)
}

/// The argument of `call` when `call` is an angle-function call at a special angle:
/// `f(k*pi)` with the reduced denominator of `k` one of [`SPECIAL_DENOMINATORS`]. `None` when
/// `call` is any other node.
fn special_angle(call: &Expr) -> Option<&Expr> {
    if let Expr::Node(Head::Fn(name), args) = call
        && let [arg] = args.as_slice()
        && ANGLE_FUNCTIONS.contains(&name.as_str())
        && let Some(k) = pi_multiple(arg)
        && SPECIAL_DENOMINATORS.contains(&i64::try_from(k.denom()).ok()?)
    {
        Some(arg)
    } else {
        None
    }
}

/// Whether `expr` is one angle-function call of `arg` — the shape `eval` leaves when it does
/// not evaluate the angle.
fn angle_call_of(expr: &Expr, arg: &Expr) -> bool {
    if let Expr::Node(Head::Fn(name), args) = expr
        && let [value_arg] = args.as_slice()
        && ANGLE_FUNCTIONS.contains(&name.as_str())
    {
        value_arg == arg
    } else {
        false
    }
}
