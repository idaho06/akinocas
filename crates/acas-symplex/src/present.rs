//! The presentation pass: rewrites a converted symplex result
//! into the form a person would write. It changes the shape, never the value.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use acas_expr::build::{div, func, int, mul, neg, pow, sym};
use acas_expr::names::CONSTANTS;
use acas_expr::{Expr, Head};
use num_bigint::{BigInt, Sign};

use crate::context::has_free_variable;
use crate::to_tree::MAX_DIFF_ORDER;

/// Rewrites a converted engine result for display, bottom-up:
///
/// 1. `exp(x)` → `e^x`;
/// 2. `x^(1/2)` → `sqrt(x)`;
/// 3. a negative leading coefficient becomes a negation: `(−c)·a·b` → `−(c·a·b)`, `(−1)·a` → `−a`;
/// 4. negative powers become a quotient: `a·b^(−k)` → `a / b^k`, `b^(−1)` → `1 / b`;
/// 5. `Add` and `Mul` are flattened: no child with the parent's head;
/// 6. The term order in a sum: a term is a
///    monomial per 6a — a quotient `m/k` of a monomial by a positive integer counts as `m`
///    (8b), and a factor of a product with no free variable counts as a numeric coefficient
///    (`sqrt(2)*x` is a monomial), the imaginary unit `i` excepted —; when every
///    term is one, they sort by descending exponent in the
///    alphabetically ordered variable names, so a constant term comes last (6b); any other sum
///    orders stably in three groups — non-monomial terms with a free variable, then monomial
///    terms with a free variable in 6b's order, then the terms without a free variable, the
///    real part (no `i`) before the imaginary part (6d); among the real constant terms the
///    irrational ones (`π`, `√2`, `√33/2`) come before the plain numbers (6e); and a two-term
///    sum `−a + b` reads `b − a` (6c);
/// 7. The factor order in a product: numbers first, then the factors by name,
///    `2·a·b`; a factor with no free variable is a number too (`sqrt(2)·x`). When
///    every factor is simple (a number, a symbol, a power of one) they sort that way; otherwise
///    a stable partition moves the numbers to the front and every other factor keeps its order;
/// 8. a rational coefficient of a quotient splits: `(1/2)·x·y^(−1)` → `x/(2·y)`;
///    Rule 8b: a non-integer rational coefficient of a
///    product without quotient factors becomes a quotient with an integer denominator:
///    `(1/2)·x` → `x/2`, `(3/4)·x` → `(3·x)/4`, `−(1/6)·x^3` → `−(x^3/6)`; a rational number
///    alone stays. A sum whose first term is such a negated quotient puts the minus on the
///    numerator, `−x^2/8 + …`;
/// 9. nested derivatives in the same variable fold: `Diff[Diff[f, x, m], x, n]` → `Diff[f, x, m+n]`.
///
/// Sums with a negated term (`a + (−b)`) are already our subtraction form.
///
/// Last, a negative fraction reads as typed: `−(1/2)` becomes
/// `(−1)/2`, the tree the parser gives `-1/2`, except as the exponent of a power and as a later
/// term of a sum, where it stays a subtraction (`x − 1/2`).
pub fn present(expr: Expr) -> Expr {
    negative_fractions_as_typed(present_inner(expr), true)
}

/// `expr` with same-head `Add` and `Mul` groups flattened (rule 5), bottom-up, and nothing
/// else changed: no term or factor is reordered. A structural rebuild that maps an
/// expression's parts in place produces nested groups; this gives them the canonical flat
/// shape without the reordering [`present`] would apply.
pub(crate) fn flatten_groups(expr: Expr) -> Expr {
    expr.map_bottom_up(|node| match node {
        Expr::Node(head @ (Head::Add | Head::Mul), children) => {
            Expr::Node(head.clone(), flatten(children, &head))
        }
        other => other,
    })
}

/// The rules above, bottom-up.
fn present_inner(expr: Expr) -> Expr {
    match expr {
        // A product presents its factors itself: rule 4a, not rule 3, handles a factor that is
        // a negative power.
        Expr::Node(Head::Mul, factors) => present_mul(factors),
        Expr::Node(head, children) => {
            present_node(head, children.into_iter().map(present_inner).collect())
        }
        leaf => leaf,
    }
}

/// Applies the node rules to a node whose children are already presented.
fn present_node(head: Head, children: Vec<Expr>) -> Expr {
    match head {
        Head::Fn(name) if name.as_str() == "exp" => match <[Expr; 1]>::try_from(children) {
            Ok([x]) => exp_as_power(x),
            Err(children) => Expr::Node(Head::Fn(name), children),
        },
        Head::Pow => match <[Expr; 2]>::try_from(children) {
            Ok([b, e]) => present_pow(b, e),
            Err(children) => Expr::Node(Head::Pow, children),
        },
        // Rule 5: no `Add` directly inside an `Add`; then rule 6: the term order, the
        // 8b quotient terms by their numerator.
        Head::Add => {
            let terms = flatten(children, &Head::Add);
            // Rule 6: each term is classified once (rule 6a's monomial map, free variable,
            // `i`), and 6b/6d/6e all read that classification.
            let mut terms: Vec<(Expr, TermClass)> = terms
                .into_iter()
                .map(|term| {
                    let class = classify_term(&term);
                    (term, class)
                })
                .collect();
            sort_terms(&mut terms);
            irrational_constants_first(&mut terms);
            let terms = two_term_order(terms.into_iter().map(|(term, _)| term).collect());
            Expr::Node(Head::Add, leading_minus_on_numerator(terms))
        }
        // Rule 9: nested derivatives in the same variable fold.
        Head::Diff => fold_diff(children),
        _ => Expr::Node(head, children),
    }
}

/// Rule 1: `exp(x)` → `e^x`. The power is presented, so `exp(1/2)` → `sqrt(e)`.
fn exp_as_power(x: Expr) -> Expr {
    present_inner(pow(sym("e"), x))
}

/// Rules 2 and 3 for a presented `Pow[b, e]` outside a product: a negative literal exponent
/// becomes a quotient, anything else follows the factor rules.
fn present_pow(b: Expr, e: Expr) -> Expr {
    match into_neg_literal(e) {
        Ok(k) => one_over(b, k),
        Err(e) => present_pow_factor(b, e),
    }
}

/// Rules for a presented `Pow[b, e]` that is a factor of a product: `b^(1/2)` → `sqrt(b)`;
/// anything else is rebuilt unchanged (rule 4a moves a negative power to the denominator).
fn present_pow_factor(b: Expr, e: Expr) -> Expr {
    if is_half(&e) {
        func("sqrt", vec![b])
    } else {
        pow(b, e)
    }
}

/// Rule 3: `b^(−k)` with `k` an `Int` or `Rational` literal → `1 / b^k` (`k == 1` → `1 / b`).
fn one_over(b: Expr, k: Expr) -> Expr {
    div(int(1), presented_power(b, k))
}

/// `b` when `k == 1`, else the presented `b^k` (rule 2 applies to it, so `b^(−1/2)` → `1 / sqrt(b)`).
fn presented_power(b: Expr, k: Expr) -> Expr {
    if is_one(&k) {
        b
    } else {
        present_inner(pow(b, k))
    }
}

/// Rules 4, 7, 8 and 8b: presents a product. A factor that is a negative power `b^(−k)` becomes a
/// denominator factor (4a); the factor lists get the canonical order, numbers first then by
/// name (rule 7); a leading non-integer rational coefficient of a product without quotient factors
/// becomes a quotient with an integer denominator (rule 8b); a leading `Neg(c)` factor with `c`
/// a literal negates the result (4b, 4d); a leading rational coefficient of a quotient splits
/// into `p / (q·…)` (rule 8).
fn present_mul(factors: Vec<Expr>) -> Expr {
    // Present the factors; a top-level negative power keeps its exponent for rule 4a.
    let presented: Vec<Expr> = factors.into_iter().map(present_factor).collect();
    // Rule 5: no `Mul` directly inside a `Mul`.
    let flat = flatten(presented, &Head::Mul);
    // Rule 4a: split into numerator and denominator factors, order kept.
    let mut numerator: Vec<Expr> = Vec::new();
    let mut denominator: Vec<Expr> = Vec::new();
    for f in flat {
        match negative_power(f) {
            Ok((b, k)) => denominator.push(presented_power(b, k)),
            Err(f) => numerator.push(f),
        }
    }
    // Rule 7: the factor order, before rule 4b looks at the leading
    // factor (a `Neg(number)` sorts as a number, so it stays in front).
    sort_factors(&mut numerator);
    sort_factors(&mut denominator);
    // Rule 8b: a non-integer rational coefficient of a product without quotient factors becomes
    // a quotient with an integer denominator. It runs before rule 4b, whose reinserted positive
    // literal must not split again.
    if denominator.is_empty()
        && let Some(value) = rational_coefficient_quotient(&mut numerator)
    {
        return value;
    }
    // Rule 4b: a leading negative literal coefficient negates the product; `−1` drops out.
    let mut negative = false;
    if !numerator.is_empty() {
        match into_neg_literal(numerator.remove(0)) {
            Ok(c) => {
                negative = true;
                if !is_one(&c) {
                    numerator.insert(0, c);
                }
            }
            Err(f) => numerator.insert(0, f),
        }
    }
    // Rule 8: a rational leading coefficient of a quotient splits.
    split_rational_coefficient(&mut numerator, &mut denominator);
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
    match into_pow(factor) {
        Ok((b, e)) => present_pow_factor(present_inner(b), present_inner(e)),
        Err(other) => present_inner(other),
    }
}

/// Splits a factor `Pow[b, Neg(k)]` with `k` an `Int` or `Rational` literal into `(b, k)` for
/// rule 4a; `Err(f)` returns the factor unchanged.
fn negative_power(f: Expr) -> Result<(Expr, Expr), Expr> {
    let (b, e) = into_pow(f)?;
    match into_neg_literal(e) {
        Ok(k) => Ok((b, k)),
        Err(e) => Err(pow(b, e)),
    }
}

/// Splits `Pow[b, e]` into `(b, e)`; anything else (a malformed `Pow` included) is `Err` unchanged.
fn into_pow(e: Expr) -> Result<(Expr, Expr), Expr> {
    match e {
        Expr::Node(Head::Pow, args) => match <[Expr; 2]>::try_from(args) {
            Ok([b, e]) => Ok((b, e)),
            Err(args) => Err(Expr::Node(Head::Pow, args)),
        },
        other => Err(other),
    }
}

/// If `e` is `Neg(c)` with `c` an `Int` or `Rational` literal, `Ok(c)` — the negative literal
/// exponent (rules 3 and 4a) or coefficient (rule 4b); otherwise `Err(e)` unchanged.
fn into_neg_literal(e: Expr) -> Result<Expr, Expr> {
    match e {
        Expr::Node(Head::Neg, args) => match <[Expr; 1]>::try_from(args) {
            Ok([c]) if matches!(c, Expr::Int(_) | Expr::Rational(_)) => Ok(c),
            Ok([c]) => Err(Expr::Node(Head::Neg, vec![c])),
            Err(args) => Err(Expr::Node(Head::Neg, args)),
        },
        other => Err(other),
    }
}

/// Whether the literal `e` is the number one.
fn is_one(e: &Expr) -> bool {
    match e {
        Expr::Int(n) => as_u64(n) == Some(1),
        Expr::Rational(q) => as_u64(q.numer()) == Some(1) && as_u64(q.denom()) == Some(1),
        _ => false,
    }
}

/// Whether `e` is the rational literal `1/2`.
pub(crate) fn is_half(e: &Expr) -> bool {
    matches!(e, Expr::Rational(q) if as_u64(q.numer()) == Some(1) && as_u64(q.denom()) == Some(2))
}

/// The value of the integer `n` when it fits in a `u64` (negative or larger integers: `None`).
fn as_u64(n: &BigInt) -> Option<u64> {
    u64::try_from(n).ok()
}

/// Builds a product from presented factors: the single factor when there is one, `Mul[...]` when
/// there are several, `Int 1` when there are none (rule 4c). `Mul` factors are flattened (rule 5).
pub(crate) fn product(factors: Vec<Expr>) -> Expr {
    let mut flat = flatten(factors, &Head::Mul);
    match flat.len() {
        0 => int(1),
        1 => flat.swap_remove(0),
        _ => mul(flat),
    }
}

/// Flattens children that are nodes of `head` into the result: no child keeps the parent's
/// head.
pub(crate) fn flatten(children: Vec<Expr>, head: &Head) -> Vec<Expr> {
    let mut flat = Vec::with_capacity(children.len());
    for child in children {
        match child {
            Expr::Node(h, inner) if &h == head => flat.extend(inner),
            other => flat.push(other),
        }
    }
    flat
}

// ---------------------------------------------------------------- rule 6: term order of a sum

/// Rule 6a: the exponent map (name → total exponent) of a monomial term, or `None` when the term
/// is not a monomial. The names are owned, so the map can be paired with its term for the sort.
/// A monomial is, after removing one optional `Neg` wrapper, a number literal, a `Sym` that is
/// not a constant, a `Pow(Sym, Int ≥ 1)` of a non-constant name, a `Mul` whose factors are all
/// of those kinds (numbers anywhere, and any factor with no free variable as a numeric
/// coefficient — `sqrt(2)`, `2^(1/3)`, `pi` —, `i` excepted), or — rule 8b's quotient
/// term — a `Div` of such a monomial by a positive integer.
fn monomial_exponents(term: &Expr) -> Option<BTreeMap<String, BigInt>> {
    let body = match term {
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [inner] => inner,
            _ => return None,
        },
        other => other,
    };
    let mut exponents = BTreeMap::new();
    match body {
        // A number literal: the constant term, with no names.
        Expr::Int(_) | Expr::Rational(_) | Expr::Decimal(_) => {}
        // Rule 8b's quotient term: `m/k` with `k` a positive integer is the monomial `m`, so
        // `x^5/120` orders as `x^5`.
        Expr::Node(Head::Div, args) => match args.as_slice() {
            [numerator, Expr::Int(k)] if is_positive(k) => return monomial_exponents(numerator),
            _ => return None,
        },
        Expr::Node(Head::Mul, factors) => {
            for factor in factors {
                match factor {
                    // Rule 6a: a factor with no free variable is a numeric
                    // coefficient (`sqrt(2)*x` is a monomial, a number literal too); the
                    // imaginary unit `i` is not one, so 6d can group the imaginary part.
                    other if is_numeric_coefficient(other) => {}
                    other => {
                        let (name, k) = symbol_factor(other)?;
                        let entry = exponents
                            .entry(name.to_owned())
                            .or_insert_with(|| BigInt::from(0));
                        *entry += k;
                    }
                }
            }
        }
        other => {
            let (name, k) = symbol_factor(other)?;
            exponents.insert(name.to_owned(), k);
        }
    }
    Some(exponents)
}

/// Rule 6a/7: whether `factor` is a numeric coefficient — any expression with no free variable
/// except one containing the imaginary unit `i` (rule 6d groups those as the imaginary part):
/// `sqrt(2)`, `2^(1/3)`, `pi` are coefficients, `x` and `i` are not.
fn is_numeric_coefficient(factor: &Expr) -> bool {
    !has_free_variable(factor) && !contains_sym(factor, "i")
}

/// Rule 6a/7: the `(name, exponent)` of a symbol factor — a non-constant `Sym` (exponent 1) or a
/// `Pow(Sym, Int ≥ 1)` of a non-constant name; `None` for anything else, constants included.
pub(crate) fn symbol_factor(factor: &Expr) -> Option<(&str, BigInt)> {
    match factor {
        Expr::Sym(name) if !is_constant(name.as_str()) => Some((name.as_str(), BigInt::from(1))),
        Expr::Node(Head::Pow, args) => match args.as_slice() {
            [Expr::Sym(name), Expr::Int(k)] if !is_constant(name.as_str()) && is_positive(k) => {
                Some((name.as_str(), k.clone()))
            }
            _ => None,
        },
        _ => None,
    }
}

/// Rule 6a/6d/6e: one sum term's classification, computed once (see [`present_node`]): its
/// rule 6a monomial exponent map, whether it has a free variable (rule 6d), and whether it
/// contains the imaginary unit `i` (rule 6d).
#[derive(Clone)]
struct TermClass {
    /// The rule 6a exponent map, `None` when the term is not a monomial.
    monomial: Option<BTreeMap<String, BigInt>>,
    /// Whether the term has a free variable.
    free: bool,
    /// Whether the term contains `i`.
    imag: bool,
}

/// Classifies one sum term (see [`TermClass`]).
fn classify_term(term: &Expr) -> TermClass {
    TermClass {
        monomial: monomial_exponents(term),
        free: has_free_variable(term),
        imag: contains_sym(term, "i"),
    }
}

/// Rule 6b/6d: the term order of a sum, in place. When every term is a monomial (rule 6a),
/// rule 6b sorts them (the sort below); otherwise rule 6d groups the terms — see
/// [`order_mixed_terms`].
fn sort_terms(terms: &mut Vec<(Expr, TermClass)>) {
    if terms.iter().all(|(_, class)| class.monomial.is_some()) {
        // The alphabetically sorted union of the terms' names.
        let names: BTreeSet<String> = terms
            .iter()
            .flat_map(|(_, class)| class.monomial.iter().flat_map(|m| m.keys().cloned()))
            .collect();
        // A stable sort by the precomputed exponent maps.
        terms.sort_by(|(_, a), (_, b)| match (&a.monomial, &b.monomial) {
            (Some(ea), Some(eb)) => compare_exponents(ea, eb, &names),
            _ => Ordering::Equal,
        });
    } else {
        // Rule 6d: not every term is a monomial.
        order_mixed_terms(terms);
    }
}

/// Rule 6d: the term order of a sum that is not all monomials,
/// in place. The terms go into three groups, concatenated, each keeping its relative order
/// unless noted: (a) terms with a free variable that are not monomials; (b) monomial terms with
/// a free variable, sorted among themselves exactly as rule 6b sorts; (c) terms without a
/// free variable (the constants), those without the imaginary unit `i` (the real part) before
/// those with it (the imaginary part).
fn order_mixed_terms(terms: &mut Vec<(Expr, TermClass)>) {
    let mut non_monomials: Vec<(Expr, TermClass)> = Vec::new();
    let mut monomials: Vec<(Expr, TermClass)> = Vec::new();
    let mut real: Vec<(Expr, TermClass)> = Vec::new();
    let mut imaginary: Vec<(Expr, TermClass)> = Vec::new();
    for (term, class) in terms.drain(..) {
        if class.free {
            if class.monomial.is_some() {
                monomials.push((term, class));
            } else {
                non_monomials.push((term, class));
            }
        } else if class.imag {
            imaginary.push((term, class));
        } else {
            real.push((term, class));
        }
    }
    // Group (b) is all monomials, so this is rule 6b's sort, not another 6d pass.
    sort_terms(&mut monomials);
    let mut ordered = non_monomials;
    ordered.extend(monomials);
    ordered.extend(real);
    ordered.extend(imaginary);
    *terms = ordered;
}

/// Whether `expr` contains a `Sym` leaf named `name` — rule 6d's imaginary unit `i`.
pub(crate) fn contains_sym(expr: &Expr, name: &str) -> bool {
    expr.any(|node| matches!(node, Expr::Sym(n) if n.as_str() == name))
}

/// Whether the integrand `body` and the bounds `lo` and `hi` of a definite integral hold no
/// imaginary unit `i` — the request side of the not-real check: a value written with `i` warns
/// only when the request itself is written without it, so `int(i*x, x, 0, 1)` answers `i/2`
/// with no warning.
pub(crate) fn request_holds_no_i(body: &Expr, lo: &Expr, hi: &Expr) -> bool {
    !contains_sym(body, "i") && !contains_sym(lo, "i") && !contains_sym(hi, "i")
}

/// The rule 6b comparison of two monomials by `names`: higher exponent first.
fn compare_exponents(
    a: &BTreeMap<String, BigInt>,
    b: &BTreeMap<String, BigInt>,
    names: &BTreeSet<String>,
) -> Ordering {
    for name in names {
        let ea = a.get(name.as_str()).unwrap_or(&BigInt::ZERO);
        let eb = b.get(name.as_str()).unwrap_or(&BigInt::ZERO);
        if ea != eb {
            return eb.cmp(ea);
        }
    }
    Ordering::Equal
}

/// Rule 6c: a two-term sum whose only negative term comes first reads `positive − negative`:
/// `−a + b` → `b − a`. Two negative terms, or only the second one, keep their order.
fn two_term_order(mut terms: Vec<Expr>) -> Vec<Expr> {
    if let [first, second] = terms.as_slice()
        && is_neg(first)
        && !is_neg(second)
    {
        terms.swap(0, 1);
    }
    terms
}

/// Whether `e` is a `Neg` node.
fn is_neg(e: &Expr) -> bool {
    matches!(e, Expr::Node(Head::Neg, _))
}

/// Rule 8b in a sum: a first term that is a negated quotient `−(n/q)` becomes `(−n)/q`, the
/// shape the parser gives a typed `-x^2/8 + …`, so the canonical text reads `-x^2/8 + 3*x/4`
/// Later terms stay `− n/q` (a subtraction).
fn leading_minus_on_numerator(mut terms: Vec<Expr>) -> Vec<Expr> {
    if let Some(Expr::Node(Head::Neg, inner)) = terms.first()
        && let [Expr::Node(Head::Div, args)] = inner.as_slice()
        && let [numerator, denominator] = args.as_slice()
    {
        terms[0] = div(neg(numerator.clone()), denominator.clone());
    }
    terms
}

/// Rule 6e: among the real constant terms of a sum (no free
/// variable, no `i` — the classification of [`TermClass`]), the irrational ones (`π`, `√2`,
/// `√33/2`) come before plain numbers, each group keeping its order: `1 + π` → `π + 1`,
/// `5/2 + √33/2` → `√33/2 + 5/2`. The constant terms keep the positions they had.
fn irrational_constants_first(terms: &mut [(Expr, TermClass)]) {
    let slots: Vec<usize> = (0..terms.len())
        .filter(|&i| !terms[i].1.free && !terms[i].1.imag)
        .collect();
    let mut constants: Vec<(Expr, TermClass)> = slots.iter().map(|&i| terms[i].clone()).collect();
    // A stable sort: irrational terms (not a number literal) first.
    constants.sort_by_key(|(term, _)| is_number_literal(term));
    for (slot, (term, class)) in slots.into_iter().zip(constants) {
        terms[slot] = (term, class);
    }
}

/// Whether `expr` is the literal integer zero.
pub(crate) fn is_zero(expr: &Expr) -> bool {
    matches!(expr, Expr::Int(n) if *n == BigInt::ZERO)
}

/// Whether `term` is a number literal, possibly negated (`2`, `5/2`, `−1/2`, `0.5`).
pub(crate) fn is_number_literal(term: &Expr) -> bool {
    match term {
        Expr::Int(_) | Expr::Rational(_) | Expr::Decimal(_) => true,
        Expr::Node(Head::Neg, inner) => {
            matches!(inner.as_slice(), [only] if is_number_literal(only))
        }
        _ => false,
    }
}

/// Which infinity `expr` reads as: `Some(Sign::Plus)` for `inf`, `Some(Sign::Minus)` for
/// `-inf`, `None` for anything finite.
pub(crate) fn infinity(expr: &Expr) -> Option<Sign> {
    match expr {
        Expr::Sym(name) if name.as_str() == "inf" => Some(Sign::Plus),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [Expr::Sym(name)] if name.as_str() == "inf" => Some(Sign::Minus),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `node` is an `inf`, `zoo` or `nan` symbol leaf.
pub(crate) fn is_special_constant(node: &Expr) -> bool {
    matches!(node, Expr::Sym(name) if matches!(name.as_str(), "inf" | "zoo" | "nan"))
}

/// Whether `node` is a `zoo` or `nan` symbol leaf.
pub(crate) fn is_undefined_constant(node: &Expr) -> bool {
    matches!(node, Expr::Sym(name) if matches!(name.as_str(), "zoo" | "nan"))
}

/// Whether `expr` holds a binder node anywhere in its tree (see [`Head::is_binder`]).
pub(crate) fn holds_binder(expr: &Expr) -> bool {
    expr.any(|node| matches!(node, Expr::Node(head, _) if head.is_binder()))
}

/// The final pass of [`present`]: `Neg(p/q)` becomes `Div(Neg(p), q)`, as the parser reads
/// `-p/q`, everywhere except as a power's exponent and as a sum's later term (`first` is
/// whether `expr` may be rewritten at this position).
fn negative_fractions_as_typed(expr: Expr, first: bool) -> Expr {
    match expr {
        Expr::Node(Head::Neg, inner) => match <[Expr; 1]>::try_from(inner) {
            Ok([Expr::Rational(q)]) if first => div(
                neg(Expr::Int(q.numer().clone())),
                Expr::Int(q.denom().clone()),
            ),
            Ok([only]) => neg(negative_fractions_as_typed(only, true)),
            Err(inner) => Expr::Node(Head::Neg, inner),
        },
        Expr::Node(Head::Pow, args) => match <[Expr; 2]>::try_from(args) {
            Ok([base, exp]) => pow(negative_fractions_as_typed(base, true), exp),
            Err(args) => Expr::Node(Head::Pow, args),
        },
        Expr::Node(Head::Add, terms) => Expr::Node(
            Head::Add,
            terms
                .into_iter()
                .enumerate()
                .map(|(i, term)| negative_fractions_as_typed(term, i == 0))
                .collect(),
        ),
        Expr::Node(head, children) => Expr::Node(
            head,
            children
                .into_iter()
                .map(|child| negative_fractions_as_typed(child, true))
                .collect(),
        ),
        leaf => leaf,
    }
}

// ---------------------------------------------------------------- rule 7: factor order of a product

/// Rule 7: orders a factor list. When every factor is simple — a number literal (a
/// `Neg(number)` counts as a number, so it stays in front for rule 4b), a non-constant `Sym`,
/// a `Pow(Sym, Int ≥ 1)` of a non-constant name, or any factor with no free variable (a
/// numeric coefficient such as `sqrt(2)`, `i` excepted) — they sort by
/// [`factor_key`]: numbers first, then by the symbol's name (`2·a·b`, `sqrt(2)·x`).
/// Otherwise a stable partition (see [`is_number_factor`]) moves the number factors to the
/// front in their original order; every other factor keeps its relative order.
fn sort_factors(factors: &mut [Expr]) {
    if factors.iter().all(is_simple_factor) {
        factors.sort_by(|a, b| factor_key(a).cmp(&factor_key(b)));
    } else {
        // A stable sort by "is a number": the numbers move to the front, the rest keeps its
        // relative order.
        factors.sort_by_key(|f| !is_number_factor(f));
    }
}

/// Rule 7: whether `factor` is a number for the stable partition of [`sort_factors`] — a
/// `Neg` of a number literal (so it stays in front for rule 4b) or any factor with no free
/// variable ([`is_numeric_coefficient`], `i` excepted).
fn is_number_factor(factor: &Expr) -> bool {
    match factor {
        // `is_number_literal` recurses into a `Neg` itself, so this is its own negation case.
        Expr::Node(Head::Neg, _) => is_number_literal(factor),
        other => is_numeric_coefficient(other),
    }
}

/// Rule 7: whether `factor` is simple for the product order (see [`sort_factors`]). A number
/// literal is covered by [`is_numeric_coefficient`] like any other factor with no free
/// variable; a `Neg` of a literal stays in front for rule 4b, a `Neg` of anything else is not
/// simple.
fn is_simple_factor(factor: &Expr) -> bool {
    match factor {
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [inner] => matches!(inner, Expr::Int(_) | Expr::Rational(_) | Expr::Decimal(_)),
            _ => false,
        },
        // Rule 7: a factor with no free variable is a number for the factor order
        // (`sqrt(2)*x`); the imaginary unit `i` is not one.
        other => is_numeric_coefficient(other) || symbol_factor(other).is_some(),
    }
}

/// Rule 7: the sort key of a simple factor — `(0, "")` for a number, `(1, name)` for a symbol or
/// a power of one.
fn factor_key(factor: &Expr) -> (u8, &str) {
    match symbol_factor(factor) {
        Some((name, _)) => (1, name),
        None => (0, ""),
    }
}

// ---------------------------------------------------------------- rule 8: rational coefficient of a quotient

/// Rule 8: when the product is a quotient and, after rule 4b, its leading numerator
/// factor is the rational `p/q` with `q ≠ 1`, that factor becomes `Int p` and `Int q` goes first
/// in the denominator list; `Int 1` drops out when other numerator factors remain.
/// `(1/2)·x·y^(−1)` → `x/(2·y)`, `(−1/2)·x^(−2)` → `−(1/(2·x^2))`.
fn split_rational_coefficient(numerator: &mut Vec<Expr>, denominator: &mut Vec<Expr>) {
    if denominator.is_empty() {
        return;
    }
    let Some((p, q)) = leading_rational(numerator) else {
        return;
    };
    if q == BigInt::ONE {
        return;
    }
    if as_u64(&p) == Some(1) && numerator.len() > 1 {
        numerator.remove(0);
    } else {
        numerator[0] = Expr::Int(p.clone());
    }
    denominator.insert(0, Expr::Int(q));
}

/// The leading `Rational(p, q)` of a factor list, if any.
fn leading_rational(factors: &[Expr]) -> Option<(BigInt, BigInt)> {
    match factors.first() {
        Some(Expr::Rational(q)) => Some((q.numer().clone(), q.denom().clone())),
        _ => None,
    }
}

// ---------------------------------------------------------------- rule 8b: rational coefficient of a product

/// The `(p, q)` of a leading `Neg(p/q)` factor, as `(−p, q)`: symplex gives `−1/6·x^3` as
/// `Mul[Neg(1/6), x^3]`.
fn leading_negated_rational(factors: &[Expr]) -> Option<(BigInt, BigInt)> {
    match factors.first() {
        Some(Expr::Node(Head::Neg, inner)) => match inner.as_slice() {
            [Expr::Rational(q)] => Some((-q.numer().clone(), q.denom().clone())),
            _ => None,
        },
        _ => None,
    }
}

/// Rule 8b: when the product has no quotient factors and, after
/// rule 7, its leading numerator factor is the non-integer rational `p/q` with other factors
/// present, that coefficient becomes a quotient with the integer denominator `q`:
/// `(1/2)·x` → `x/2`, `(3/4)·x` → `(3·x)/4`, `(1/2)·n·(n + 1)` → `n*(n + 1)/2`. `Int p` replaces the
/// rational (it drops out when `|p| == 1`, the other factors keep their order), and a negative
/// coefficient `−p/q` negates the quotient: `−(1/6)·x^3` → `−(x^3/6)`. A rational number alone
/// (`numerator.len() < 2`) is not a coefficient and stays. Returns `None` when the product is not
/// such a coefficient times other factors.
fn rational_coefficient_quotient(numerator: &mut Vec<Expr>) -> Option<Expr> {
    let (p, q) = leading_rational(numerator).or_else(|| leading_negated_rational(numerator))?;
    if q == BigInt::ONE || numerator.len() < 2 {
        return None;
    }
    let negative = p.sign() == Sign::Minus;
    let p = if negative { -p } else { p };
    if as_u64(&p) == Some(1) {
        numerator.remove(0);
    } else {
        numerator[0] = Expr::Int(p);
    }
    let value = div(product(std::mem::take(numerator)), Expr::Int(q));
    Some(if negative { neg(value) } else { value })
}

// ---------------------------------------------------------------- rule 9: nested derivatives fold

/// Rule 9: `Diff[Diff[f, x, m], x, n]` with the same variable `x` and integer orders `m`, `n`
/// folds into `Diff[f, x, m + n]` (bottom-up, so deeper nests fold fully), but only while
/// `m + n` is within [`MAX_DIFF_ORDER`]: the engine refuses a higher order, and clamping
/// would change the value. Different variables or non-`Int` orders stay nested.
fn fold_diff(children: Vec<Expr>) -> Expr {
    if let [Expr::Node(Head::Diff, inner), Expr::Sym(var), Expr::Int(n)] = children.as_slice()
        && let [f, Expr::Sym(inner_var), Expr::Int(m)] = inner.as_slice()
        && inner_var == var
    {
        let total = m + n;
        if total <= BigInt::from(MAX_DIFF_ORDER) {
            return Expr::Node(
                Head::Diff,
                vec![f.clone(), Expr::Sym(var.clone()), Expr::Int(total)],
            );
        }
    }
    Expr::Node(Head::Diff, children)
}

// ---------------------------------------------------------------- small predicates

/// Whether `name` is one of the reserved constants (`pi`, `e`, `i`, `inf`, `zoo`, `nan`) — not a
/// variable.
fn is_constant(name: &str) -> bool {
    CONSTANTS.contains(&name)
}

/// Whether the integer `k` is ≥ 1 (normal-form integers are ≥ 0).
fn is_positive(k: &BigInt) -> bool {
    k.sign() == Sign::Plus
}
