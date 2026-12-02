//! Equation arithmetic (input-syntax.md R2–R4, ADR 0018): arithmetic on a relation operand is
//! applied to both sides, giving one relation. A purely syntactic rewrite of the parsed tree; the
//! result is not simplified.

use crate::ast::{Expr, Head};
use crate::error::ParseErrorKind;
use num_bigint::Sign;
use std::cmp::Ordering;

/// Rewrites every arithmetic node that has a relation operand into one relation, bottom-up
/// (R2, R3), and rejects relations anywhere else (R4). The input and output are in normal form.
///
/// - `+`: the other terms are added to both sides; two relations are added side by side when
///   they are the same kind (`=` with `=`, `<` with `<`, …; never `≠` with `≠`).
/// - `-x` (negation): both sides negated; an inequality flips (`<` ↔ `>`, `≤` ↔ `≥`).
/// - `·` and `/` (relation on the left of `/`): both sides multiplied or divided. For `=` any
///   factor. For an inequality or `≠` the factor must be a non-zero number (a numeric literal,
///   its negation, or products and quotients of those); a negative number flips an inequality.
/// - `expr / relation`: only for `=`. `relation ^ expr`: only for `=`.
/// - A one-argument function of a relation: only for `=`.
/// - Anything else with a relation inside is `RelationOperand`.
pub fn distribute_relations(expr: Expr) -> Result<Expr, ParseErrorKind> {
    match expr {
        Expr::Node(head, children) => {
            let children = children
                .into_iter()
                .map(distribute_relations)
                .collect::<Result<Vec<_>, _>>()?;
            distribute_node(head, children)
        }
        other => Ok(other),
    }
}

/// Rewrites one node whose children are already rewritten: a relation child now sits directly
/// under `head`, so only the direct children are inspected.
fn distribute_node(head: Head, children: Vec<Expr>) -> Result<Expr, ParseErrorKind> {
    if is_relation_head(&head) {
        // A relation whose side is itself a relation: `(a < b) = c`, `y = #4` (R4).
        return if children.iter().any(|c| relation_parts(c).is_some()) {
            Err(ParseErrorKind::RelationOperand)
        } else {
            Ok(Expr::Node(head, children))
        };
    }
    match head {
        Head::Neg => {
            if let [a] = children.as_slice()
                && let Some((h, l, r)) = relation_parts(a)
            {
                return Ok(Expr::Node(
                    flip(h),
                    vec![
                        Expr::Node(Head::Neg, vec![l.clone()]),
                        Expr::Node(Head::Neg, vec![r.clone()]),
                    ],
                ));
            }
            Ok(Expr::Node(Head::Neg, children))
        }
        Head::Add => {
            let rels: Vec<Head> = children
                .iter()
                .filter_map(|c| relation_parts(c).map(|(h, _, _)| h))
                .collect();
            match rels.as_slice() {
                [] => Ok(Expr::Node(Head::Add, children)),
                [h] => {
                    let (lhs, rhs) = split_sides(children);
                    Ok(Expr::Node(
                        h.clone(),
                        vec![rebuild_add(lhs), rebuild_add(rhs)],
                    ))
                }
                [first, rest @ ..] => {
                    if rest.iter().all(|h| h == first) && *first != Head::Ne {
                        let (lhs, rhs) = split_sides(children);
                        Ok(Expr::Node(
                            first.clone(),
                            vec![rebuild_add(lhs), rebuild_add(rhs)],
                        ))
                    } else {
                        Err(ParseErrorKind::MixedRelations)
                    }
                }
            }
        }
        Head::Mul => {
            let rels: Vec<Head> = children
                .iter()
                .filter_map(|c| relation_parts(c).map(|(h, _, _)| h))
                .collect();
            match rels.as_slice() {
                [] => Ok(Expr::Node(Head::Mul, children)),
                [h] => {
                    // For `=` any factor is allowed; an inequality needs a non-zero numeric
                    // factor, and a negative one flips the direction (R3).
                    let h = if *h == Head::Eq {
                        h.clone()
                    } else {
                        match factors_sign(&children) {
                            Some(Ordering::Greater) => h.clone(),
                            Some(Ordering::Less) => flip(h.clone()),
                            _ => return Err(ParseErrorKind::UnknownSign),
                        }
                    };
                    let (lhs, rhs) = split_sides(children);
                    Ok(Expr::Node(h, vec![rebuild_mul(lhs), rebuild_mul(rhs)]))
                }
                _ => Err(ParseErrorKind::RelationOperand),
            }
        }
        Head::Div => {
            let [a, b] = children.as_slice() else {
                return Ok(Expr::Node(Head::Div, children));
            };
            let ra = relation_parts(a).map(|(h, l, r)| (h, l.clone(), r.clone()));
            let rb = relation_parts(b).map(|(h, l, r)| (h, l.clone(), r.clone()));
            match (ra, rb) {
                (Some((h, l, r)), None) => {
                    let h = if h == Head::Eq {
                        h
                    } else {
                        match number_sign(b) {
                            Some(Ordering::Greater) => h,
                            Some(Ordering::Less) => flip(h),
                            _ => return Err(ParseErrorKind::UnknownSign),
                        }
                    };
                    Ok(Expr::Node(
                        h,
                        vec![
                            Expr::Node(Head::Div, vec![l, b.clone()]),
                            Expr::Node(Head::Div, vec![r, b.clone()]),
                        ],
                    ))
                }
                (None, Some((h, l, r))) => {
                    if h == Head::Eq {
                        Ok(Expr::Node(
                            Head::Eq,
                            vec![
                                Expr::Node(Head::Div, vec![a.clone(), l]),
                                Expr::Node(Head::Div, vec![a.clone(), r]),
                            ],
                        ))
                    } else {
                        Err(ParseErrorKind::RelationOperand)
                    }
                }
                (Some(_), Some(_)) => Err(ParseErrorKind::RelationOperand),
                (None, None) => Ok(Expr::Node(Head::Div, vec![a.clone(), b.clone()])),
            }
        }
        Head::Pow => {
            let [base, exp] = children.as_slice() else {
                return Ok(Expr::Node(Head::Pow, children));
            };
            match relation_parts(base).map(|(h, l, r)| (h, l.clone(), r.clone())) {
                Some((h, l, r)) => {
                    if h == Head::Eq {
                        Ok(Expr::Node(
                            Head::Eq,
                            vec![
                                Expr::Node(Head::Pow, vec![l, exp.clone()]),
                                Expr::Node(Head::Pow, vec![r, exp.clone()]),
                            ],
                        ))
                    } else {
                        Err(ParseErrorKind::RelationOperand)
                    }
                }
                None => {
                    if relation_parts(exp).is_some() {
                        Err(ParseErrorKind::RelationOperand)
                    } else {
                        Ok(Expr::Node(Head::Pow, vec![base.clone(), exp.clone()]))
                    }
                }
            }
        }
        Head::Fn(_) | Head::Call(_) => {
            if !children.iter().any(|c| relation_parts(c).is_some()) {
                return Ok(Expr::Node(head, children));
            }
            match children.as_slice() {
                [only] => match relation_parts(only).map(|(h, l, r)| (h, l.clone(), r.clone())) {
                    Some((Head::Eq, l, r)) => Ok(Expr::Node(
                        Head::Eq,
                        vec![
                            Expr::Node(head.clone(), vec![l]),
                            Expr::Node(head.clone(), vec![r]),
                        ],
                    )),
                    _ => Err(ParseErrorKind::RelationOperand),
                },
                _ => Err(ParseErrorKind::RelationOperand),
            }
        }
        // A relation on the right side of a definition is fine; the target is never a relation.
        Head::Define => Ok(Expr::Node(Head::Define, children)),
        _ => {
            if children.iter().any(|c| relation_parts(c).is_some()) {
                Err(ParseErrorKind::RelationOperand)
            } else {
                Ok(Expr::Node(head, children))
            }
        }
    }
}

/// Whether `expr` is a relation node (`=`, `≠`, `<`, `≤`, `>`, `≥`).
pub(crate) fn is_relation(expr: &Expr) -> bool {
    relation_parts(expr).is_some()
}

/// Whether `head` is one of the six relation heads.
fn is_relation_head(head: &Head) -> bool {
    matches!(
        head,
        Head::Eq | Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge
    )
}

/// If `expr` is a relation node, its head and both sides.
fn relation_parts(expr: &Expr) -> Option<(Head, &Expr, &Expr)> {
    let Expr::Node(head, children) = expr else {
        return None;
    };
    if !is_relation_head(head) {
        return None;
    }
    let [l, r] = children.as_slice() else {
        return None;
    };
    Some((head.clone(), l, r))
}

/// The relation head with the direction flipped (`<` ↔ `>`, `≤` ↔ `≥`); `=` and `≠` stay.
fn flip(head: Head) -> Head {
    match head {
        Head::Lt => Head::Gt,
        Head::Gt => Head::Lt,
        Head::Le => Head::Ge,
        Head::Ge => Head::Le,
        other => other,
    }
}

/// Splits `terms` into the two sides of an `Add`/`Mul` with relation terms: each relation is
/// replaced by its left side on the left and its right side on the right; every other term goes
/// to both sides, keeping the order.
fn split_sides(terms: Vec<Expr>) -> (Vec<Expr>, Vec<Expr>) {
    let mut lhs = Vec::with_capacity(terms.len());
    let mut rhs = Vec::with_capacity(terms.len());
    for term in terms {
        match relation_parts(&term) {
            Some((_, l, r)) => {
                lhs.push(l.clone());
                rhs.push(r.clone());
            }
            None => {
                lhs.push(term.clone());
                rhs.push(term);
            }
        }
    }
    (lhs, rhs)
}

/// The sign of the product of the non-relation factors of `factors`: `Some(Greater)`/`Some(Less)`
/// for a known non-zero sign, `Some(Equal)` when a factor is zero, `None` when some factor's sign
/// is unknown.
fn factors_sign(factors: &[Expr]) -> Option<Ordering> {
    let mut sign = Ordering::Greater;
    for factor in factors {
        if relation_parts(factor).is_some() {
            continue;
        }
        sign = times(sign, number_sign(factor)?);
    }
    Some(sign)
}

/// The sign of `expr` when it is a number, a negation, or a product or quotient of those:
/// `Some(Greater)` positive, `Some(Equal)` zero, `Some(Less)` negative, `None` when the sign is
/// unknown (a symbol, a function, …).
fn number_sign(expr: &Expr) -> Option<Ordering> {
    match expr {
        Expr::Int(n) => Some(sign_of(n.sign())),
        Expr::Decimal(d) => Some(sign_of(d.mantissa.sign())),
        Expr::Rational(r) => Some(sign_of(r.numer().sign())),
        Expr::Node(Head::Neg, children) => match children.as_slice() {
            [a] => number_sign(a).map(Ordering::reverse),
            _ => None,
        },
        Expr::Node(Head::Mul, factors) => {
            let mut sign = Ordering::Greater;
            for factor in factors {
                sign = times(sign, number_sign(factor)?);
            }
            Some(sign)
        }
        Expr::Node(Head::Div, children) => match children.as_slice() {
            [a, b] => {
                let sa = number_sign(a)?;
                let sb = number_sign(b)?;
                if sb == Ordering::Equal {
                    None // division by zero has no sign
                } else {
                    Some(times(sa, sb))
                }
            }
            _ => None,
        },
        _ => None,
    }
}

/// The sign of a product `a · b`.
fn times(a: Ordering, b: Ordering) -> Ordering {
    match (a, b) {
        (Ordering::Equal, _) | (_, Ordering::Equal) => Ordering::Equal,
        (Ordering::Less, Ordering::Less) | (Ordering::Greater, Ordering::Greater) => {
            Ordering::Greater
        }
        _ => Ordering::Less,
    }
}

/// The `Ordering` of a `num_bigint::Sign`.
fn sign_of(sign: Sign) -> Ordering {
    match sign {
        Sign::Minus => Ordering::Less,
        Sign::NoSign => Ordering::Equal,
        Sign::Plus => Ordering::Greater,
    }
}

/// Builds a flat `Add` over `terms`, splicing the children of `Add` terms in (normal form keeps
/// `Add` flat); a single term is returned unchanged.
fn rebuild_add(terms: Vec<Expr>) -> Expr {
    rebuild_flat(Head::Add, terms)
}

/// Builds a flat `Mul` over `factors`, splicing the children of `Mul` factors in; a single factor
/// is returned unchanged.
fn rebuild_mul(factors: Vec<Expr>) -> Expr {
    rebuild_flat(Head::Mul, factors)
}

/// Splices same-head children into `terms` and builds the flat n-ary node `head` over them.
fn rebuild_flat(head: Head, terms: Vec<Expr>) -> Expr {
    let mut flat = Vec::with_capacity(terms.len());
    for term in terms {
        match term {
            Expr::Node(h, children) if h == head => flat.extend(children),
            other => flat.push(other),
        }
    }
    if flat.len() == 1
        && let Some(only) = flat.pop()
    {
        return only;
    }
    Expr::Node(head, flat)
}
