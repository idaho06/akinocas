//! The presentation pass (implementation-plan P2.5; S1 §6): rewrites a converted symplex result
//! into the form a person would write. It changes the shape, never the value.

use acas_expr::build::{div, func, int, mul, neg, pow, sym};
use acas_expr::{Expr, Head};
use num_bigint::BigInt;

/// Rewrites a converted engine result for display, bottom-up:
///
/// 1. `exp(x)` → `e^x`;
/// 2. `x^(1/2)` → `sqrt(x)`;
/// 3. a negative leading coefficient becomes a negation: `(−c)·a·b` → `−(c·a·b)`, `(−1)·a` → `−a`;
/// 4. negative powers become a quotient: `a·b^(−k)` → `a / b^k`, `b^(−1)` → `1 / b`.
///
/// Sums with a negated term (`a + (−b)`) are already our subtraction form.
pub fn present(expr: Expr) -> Expr {
    match expr {
        // A product presents its factors itself: rule 4a, not rule 3, handles a factor that is
        // a negative power.
        Expr::Node(Head::Mul, factors) => present_mul(factors),
        Expr::Node(head, children) => {
            present_node(head, children.into_iter().map(present).collect())
        }
        leaf => leaf,
    }
}

/// Applies the node rules to a node whose children are already presented.
fn present_node(head: Head, children: Vec<Expr>) -> Expr {
    match head {
        Head::Fn(name) if name.as_str() == "exp" => {
            if let [x] = children.as_slice() {
                exp_as_power(x)
            } else {
                Expr::Node(Head::Fn(name), children)
            }
        }
        Head::Pow => {
            if let [b, e] = children.as_slice() {
                present_pow(b, e, false)
            } else {
                Expr::Node(Head::Pow, children)
            }
        }
        // Rule 5: no `Add` directly inside an `Add`.
        Head::Add => Expr::Node(Head::Add, flatten(children, &Head::Add)),
        _ => Expr::Node(head, children),
    }
}

/// Rule 1: `exp(x)` → `e^x`. The power is presented, so `exp(1/2)` → `sqrt(e)`.
fn exp_as_power(x: &Expr) -> Expr {
    present(pow(sym("e"), x.clone()))
}

/// Rules 2 and 3 for a `Pow[b, e]` whose children are presented. `in_product` suppresses rule 3:
/// inside a product, rule 4a moves a negative power to the denominator instead.
fn present_pow(b: &Expr, e: &Expr, in_product: bool) -> Expr {
    if is_half(e) {
        sqrt_of(b)
    } else if !in_product && let Some(k) = neg_literal(e) {
        one_over(b, k)
    } else {
        pow(b.clone(), e.clone())
    }
}

/// Rule 2: `b^(1/2)` → `sqrt(b)`.
fn sqrt_of(b: &Expr) -> Expr {
    func("sqrt", vec![b.clone()])
}

/// Rule 3: `b^(−k)` with `k` an `Int` or `Rational` literal → `1 / b^k` (`k == 1` → `1 / b`).
fn one_over(b: &Expr, k: &Expr) -> Expr {
    let p = if is_one(k) {
        b.clone()
    } else {
        present(pow(b.clone(), k.clone()))
    };
    div(int(1), p)
}

/// Rule 4: presents a product. A factor that is a negative power `b^(−k)` becomes a denominator
/// factor (4a); a leading `Neg(c)` factor with `c` a literal negates the result (4b, 4d).
fn present_mul(factors: Vec<Expr>) -> Expr {
    // Present the factors; a top-level negative power keeps its exponent for rule 4a.
    let presented: Vec<Expr> = factors.into_iter().map(present_factor).collect();
    // Rule 5: no `Mul` directly inside a `Mul`.
    let flat = flatten(presented, &Head::Mul);
    // Rule 4a: split into numerator and denominator factors, order kept.
    let mut numerator: Vec<Expr> = Vec::new();
    let mut denominator: Vec<Expr> = Vec::new();
    for f in flat {
        if let Some((b, k)) = negative_power(&f) {
            denominator.push(denominator_factor(b, k));
        } else {
            numerator.push(f);
        }
    }
    // Rule 4b: a leading negative literal coefficient negates the product; `−1` drops out.
    let mut negative = false;
    if let Some(c) = numerator.first().and_then(neg_literal) {
        negative = true;
        if is_one(c) {
            numerator.remove(0);
        } else {
            numerator[0] = c.clone();
        }
    }
    // Rule 4c: the value is `N / D`, or just `N` without denominator factors.
    let n = product(numerator);
    let value = if denominator.is_empty() {
        n
    } else {
        div(n, product(denominator))
    };
    // Rule 4d.
    if negative { neg(value) } else { value }
}

/// Presents one factor of a product. A top-level `Pow` keeps a negative literal exponent for
/// rule 4a (rule 3 applies only outside a product); every other rule applies as usual.
fn present_factor(factor: Expr) -> Expr {
    match factor {
        Expr::Node(Head::Pow, args) => {
            let args: Vec<Expr> = args.into_iter().map(present).collect();
            if let [b, e] = args.as_slice() {
                present_pow(b, e, true)
            } else {
                Expr::Node(Head::Pow, args)
            }
        }
        other => present(other),
    }
}

/// If `f` is `Pow[b, Neg(k)]` with `k` an `Int` or `Rational` literal, returns `(b, k)` (rule 4a).
fn negative_power(f: &Expr) -> Option<(&Expr, &Expr)> {
    if let Expr::Node(Head::Pow, args) = f
        && let [b, e] = args.as_slice()
        && let Some(k) = neg_literal(e)
    {
        Some((b, k))
    } else {
        None
    }
}

/// The denominator factor for `b^(−k)`: `b` when `k == 1`, else the presented `b^k` (rule 2
/// applies to it, so `b^(−1/2)` → `1 / sqrt(b)`).
fn denominator_factor(b: &Expr, k: &Expr) -> Expr {
    if is_one(k) {
        b.clone()
    } else {
        present(pow(b.clone(), k.clone()))
    }
}

/// If `e` is `Neg(c)` with `c` an `Int` or `Rational` literal, returns `c`: the negative literal
/// exponent (rules 3 and 4a) or coefficient (rule 4b).
fn neg_literal(e: &Expr) -> Option<&Expr> {
    if let Expr::Node(Head::Neg, children) = e
        && let [c] = children.as_slice()
        && matches!(c, Expr::Int(_) | Expr::Rational(_))
    {
        Some(c)
    } else {
        None
    }
}

/// Whether the literal `e` is the number one.
fn is_one(e: &Expr) -> bool {
    match e {
        Expr::Int(n) => n == &BigInt::from(1),
        Expr::Rational(q) => q.numer() == &BigInt::from(1) && q.denom() == &BigInt::from(1),
        _ => false,
    }
}

/// Whether `e` is the rational literal `1/2`.
fn is_half(e: &Expr) -> bool {
    matches!(e, Expr::Rational(q) if q.numer() == &BigInt::from(1) && q.denom() == &BigInt::from(2))
}

/// Builds a product from presented factors: the single factor when there is one, `Mul[...]` when
/// there are several, `Int 1` when there are none (rule 4c). `Mul` factors are flattened (rule 5).
fn product(factors: Vec<Expr>) -> Expr {
    let mut flat = flatten(factors, &Head::Mul);
    match flat.len() {
        0 => int(1),
        1 => flat.swap_remove(0),
        _ => mul(flat),
    }
}

/// Flattens children that are nodes of `head` into the result (rule 5): no `Add` inside an `Add`,
/// no `Mul` inside a `Mul`.
fn flatten(children: Vec<Expr>, head: &Head) -> Vec<Expr> {
    let mut flat = Vec::with_capacity(children.len());
    for child in children {
        match child {
            Expr::Node(h, inner) if &h == head => flat.extend(inner),
            other => flat.push(other),
        }
    }
    flat
}
