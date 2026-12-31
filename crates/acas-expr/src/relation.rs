//! Equation arithmetic: arithmetic on a relation operand is
//! applied to both sides, giving one relation. A purely syntactic rewrite of the parsed tree; the
//! result is not simplified.

use crate::ast::{Expr, Head, build};
use crate::error::ParseErrorKind;
use crate::names::{is_optimize_function, is_piecewise_function, is_solve_function};
use num_bigint::Sign;
use std::cmp::Ordering;

/// A relation error with the child at fault: `child` is the index (in the `children` passed to
/// [`distribute_node`]) of the operand the error is about — the relation that cannot be used
/// there, the factor or divisor of unknown or zero sign, or the first relation term that cannot
/// be combined. The caller turns it into the error span.
pub(crate) struct RelationError {
    /// What went wrong.
    pub(crate) kind: ParseErrorKind,
    /// Index of the child at fault.
    pub(crate) child: usize,
}

/// Rewrites one arithmetic node with a relation operand into one relation, and rejects
/// relations anywhere else. The parser calls it for every node it builds, so the children
/// are already rewritten: a relation child sits directly under `head`, and only the direct
/// children are inspected. The input and output are in normal form.
///
/// - `+`: the other terms are added to both sides; two relations are added side by side when
///   they are the same kind (`=` with `=`, `<` with `<`, …; never `≠` with `≠`).
/// - `-x` (negation): both sides negated; an inequality flips (`<` ↔ `>`, `≤` ↔ `≥`).
/// - `·` and `/` (relation on the left of `/`): both sides multiplied or divided. For `=` any
///   factor. For an inequality or `≠` the factor must be a non-zero number (a numeric literal,
///   its negation, or products and quotients of those); a negative number flips an inequality.
/// - `expr / relation`: only for `=`. `relation ^ expr`: only for `=`; a relation,
///   chain or `and`/`or` as the exponent is `RelationOperand`.
/// - A one-argument function of a relation, and the transpose of one: only for `=`.
/// - `solve(eq, unknowns)`: the equation (or system) stays an argument; a relation among
///   the unknowns is `RelationOperand`.
/// - `maximize(f, constraints)` and `minimize(f, constraints)`: the constraints (child 1)
///   stay an argument — a relation, a chain, an `and`/`or` or a vector of them; a relation
///   as the objective (child 0) is `RelationOperand`.
/// - `piecewise(v1, c1, v2, c2, …)`: the conditions (the odd children, 0-based — the 2nd,
///   4th, … argument) stay conditions; a condition in a value position is `RelationOperand`.
/// - An `and`/`or` node joins conditions: every child must be a relation, a chain or another
///   `and`/`or`; the first child that is none is `NotACondition`.
/// - A chained relation and an `and`/`or` node are not relations, but like one they stay only
///   on their own, in a vector, on the right of `:=`, as `solve`'s equation argument, as an
///   optimization function's constraints argument, as a piecewise condition or as a child of
///   `and`/`or`; anywhere else they are `RelationOperand`.
/// - Anything else with a relation inside is `RelationOperand`.
///
/// On error, the child at fault is reported in the [`RelationError`].
pub(crate) fn distribute_node(head: Head, children: Vec<Expr>) -> Result<Expr, RelationError> {
    if head.is_relation() {
        // A relation whose side is itself a relation, a chain or an `and`/`or`:
        // `(a < b) = c`, `(a < b < c) = d`.
        return no_relation_child(head, children);
    }
    // An `and`/`or` node joins conditions: every child must be one, and the node is built as
    // it is — arithmetic never applies to a condition.
    if matches!(head, Head::And | Head::Or) {
        return match children.iter().position(|c| !is_condition(c)) {
            Some(i) => Err(RelationError {
                kind: ParseErrorKind::NotACondition,
                child: i,
            }),
            None => Ok(Expr::Node(head, children)),
        };
    }
    // A chain or an `and`/`or` node is not a relation, but like one it may only sit where a
    // relation may sit without arithmetic applying to it: in a vector, on the right of `:=`,
    // as `solve`'s equation argument, as an optimization function's constraints argument, or
    // as a piecewise condition (the piecewise arm checks the value positions). Anywhere else
    // the child is `RelationOperand`.
    let condition_stays = matches!(head, Head::Vector | Head::Define)
        || matches!(&head, Head::Fn(name) if is_solve_function(name.as_str()))
        || matches!(&head, Head::Fn(name) if is_optimize_function(name.as_str()))
        || matches!(&head, Head::Fn(name) if is_piecewise_function(name.as_str()));
    if !condition_stays && let Some(i) = children.iter().position(|c| is_chain(c) || is_and_or(c)) {
        return Err(RelationError {
            kind: ParseErrorKind::RelationOperand,
            child: i,
        });
    }
    match head {
        Head::Neg => match <[Expr; 1]>::try_from(children) {
            Err(children) => Ok(Expr::Node(Head::Neg, children)),
            Ok([a]) => match into_relation_parts(a) {
                // Both sides negated; an inequality flips (`<` ↔ `>`, `≤` ↔ `≥`).
                Ok((h, l, r)) => Ok(build::node(flip(h), vec![build::neg(l), build::neg(r)])),
                Err(a) => Ok(build::neg(a)),
            },
        },
        Head::Add => {
            let rels = relation_children(&children);
            let h = match rels.as_slice() {
                [] => return Ok(Expr::Node(Head::Add, children)),
                // One relation, or several of the same kind (`=` with `=`, `<` with `<`, …;
                // never `≠` with `≠`): the other terms go to both sides.
                [(_, h)] => h.clone(),
                [(_, first), rest @ ..] => {
                    // The term at fault is the first relation term that cannot be combined with
                    // the first relation: one whose head differs from it, or the second
                    // relation term when the first is `≠`.
                    match rest.iter().find(|(_, h)| h != first || *first == Head::Ne) {
                        Some(&(i, _)) => {
                            return Err(RelationError {
                                kind: ParseErrorKind::MixedRelations,
                                child: i,
                            });
                        }
                        None => first.clone(),
                    }
                }
            };
            Ok(distribute_nary(h, Head::Add, children))
        }
        Head::Mul => {
            let rels = relation_children(&children);
            let h = match rels.as_slice() {
                [] => return Ok(Expr::Node(Head::Mul, children)),
                [(_, h)] => h.clone(),
                // Two or more relations: the second relation factor is at fault.
                [_, (i, _), ..] => {
                    return Err(RelationError {
                        kind: ParseErrorKind::RelationOperand,
                        child: *i,
                    });
                }
            };
            // For `=` any factor is allowed; an inequality needs a non-zero numeric factor, and
            // a negative one flips the direction. The factor at fault is the first
            // non-relation factor whose sign is unknown or zero.
            let h = scaled_head(h, factors_sign(&children)).map_err(|kind| RelationError {
                kind,
                child: unknown_sign_child(&children),
            })?;
            Ok(distribute_nary(h, Head::Mul, children))
        }
        Head::Div => match <[Expr; 2]>::try_from(children) {
            Err(children) => Ok(Expr::Node(Head::Div, children)),
            Ok([a, b]) => match (into_relation_parts(a), into_relation_parts(b)) {
                (Ok((h, l, r)), Err(b)) => {
                    // The divisor must have a known non-zero sign for an inequality or `≠`; a
                    // negative one flips the direction. The divisor is at fault.
                    let h = scaled_head(h, number_sign(&b))
                        .map_err(|kind| RelationError { kind, child: 1 })?;
                    Ok(build::node(
                        h,
                        vec![build::div(l, b.clone()), build::div(r, b)],
                    ))
                }
                (Err(a), Ok((h, l, r))) => {
                    // `expr / relation`: only for `=`. The relation is at fault.
                    if h == Head::Eq {
                        Ok(build::eq(build::div(a.clone(), l), build::div(a, r)))
                    } else {
                        Err(RelationError {
                            kind: ParseErrorKind::RelationOperand,
                            child: 1,
                        })
                    }
                }
                (Ok(_), Ok(_)) => Err(RelationError {
                    kind: ParseErrorKind::RelationOperand,
                    child: 1,
                }),
                (Err(a), Err(b)) => Ok(build::div(a, b)),
            },
        },
        Head::Pow => match <[Expr; 2]>::try_from(children) {
            Err(children) => Ok(Expr::Node(Head::Pow, children)),
            Ok([base, exp]) => {
                // A relation as the exponent is refused: spliced into `l^exp = r^exp` it
                // would sit inside a `Pow` operand, which prints as text that does not
                // reparse. A chain never reaches this arm — the chain check at the top of
                // `distribute_node` refuses it first. The exponent is at fault.
                if is_relation(&exp) {
                    return Err(RelationError {
                        kind: ParseErrorKind::RelationOperand,
                        child: 1,
                    });
                }
                match into_relation_parts(base) {
                    // `relation ^ expr`: only for `=`. The base is at fault.
                    Ok((h, l, r)) => {
                        if h == Head::Eq {
                            Ok(build::eq(build::pow(l, exp.clone()), build::pow(r, exp)))
                        } else {
                            Err(RelationError {
                                kind: ParseErrorKind::RelationOperand,
                                child: 0,
                            })
                        }
                    }
                    Err(base) => Ok(build::pow(base, exp)),
                }
            }
        },
        // `solve(eq, unknowns)`: the equation (child 0) is an argument, so it stays as it is
        // — a relation or a vector of relations; a relation among the unknowns (child 1) is
        // refused.
        Head::Fn(name) if is_solve_function(name.as_str()) => {
            match <[Expr; 2]>::try_from(children) {
                Ok([eq, unknowns]) => {
                    // A condition among the unknowns is refused.
                    if is_condition(&unknowns) {
                        return Err(RelationError {
                            kind: ParseErrorKind::RelationOperand,
                            child: 1,
                        });
                    }
                    Ok(Expr::Node(Head::Fn(name), vec![eq, unknowns]))
                }
                Err(children) => no_relation_child(Head::Fn(name), children),
            }
        }
        // `maximize(f, constraints)` and `minimize(f, constraints)`: the constraints
        // (child 1) are an argument, so a condition stays as it is — alone or in a
        // vector; a condition as the objective (child 0) is refused.
        Head::Fn(name) if is_optimize_function(name.as_str()) => {
            match <[Expr; 2]>::try_from(children) {
                Ok([objective, constraints]) => {
                    if is_condition(&objective) {
                        return Err(RelationError {
                            kind: ParseErrorKind::RelationOperand,
                            child: 0,
                        });
                    }
                    Ok(Expr::Node(Head::Fn(name), vec![objective, constraints]))
                }
                Err(children) => no_relation_child(Head::Fn(name), children),
            }
        }
        // `piecewise(v1, c1, …)`: the conditions (odd children) stay conditions, so they are
        // arguments as they are; a condition in a value position (even child) is refused.
        Head::Fn(name) if is_piecewise_function(name.as_str()) => {
            match children
                .iter()
                .enumerate()
                .find(|(i, c)| i % 2 == 0 && is_condition(c))
            {
                Some((i, _)) => Err(RelationError {
                    kind: ParseErrorKind::RelationOperand,
                    child: i,
                }),
                None => Ok(Expr::Node(Head::Fn(name), children)),
            }
        }
        // A one-argument function or the transpose of a relation: only for `=`. The argument
        // is at fault.
        Head::Fn(_) | Head::Call(_) | Head::Transpose => match <[Expr; 1]>::try_from(children) {
            Ok([only]) => match into_relation_parts(only) {
                Ok((Head::Eq, l, r)) => Ok(build::eq(
                    build::node(head.clone(), vec![l]),
                    build::node(head, vec![r]),
                )),
                Ok(_) => Err(RelationError {
                    kind: ParseErrorKind::RelationOperand,
                    child: 0,
                }),
                Err(only) => Ok(Expr::Node(head, vec![only])),
            },
            Err(children) => no_relation_child(head, children),
        },
        // A relation on the right side of a definition is fine; the target is never a relation.
        Head::Define => Ok(Expr::Node(Head::Define, children)),
        // A vector may hold relations: a system, an `EIGENVALUES` result.
        Head::Vector => Ok(Expr::Node(Head::Vector, children)),
        _ => no_relation_child(head, children),
    }
}

/// Whether `expr` is a relation node (`=`, `≠`, `<`, `≤`, `>`, `≥`).
pub(crate) fn is_relation(expr: &Expr) -> bool {
    relation_parts(expr).is_some()
}

/// Whether `expr` is a chained relation node (`Head::Chain`).
fn is_chain(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::Chain(_), _))
}

/// Whether `expr` is a relation or a chained relation: arithmetic never applies to either, so
/// both may only sit where a relation may sit.
pub fn is_relation_or_chain(expr: &Expr) -> bool {
    is_relation(expr) || is_chain(expr)
}

/// Whether `expr` is a condition: a relation, a chained relation, or an `And`/`Or` node joining
/// conditions.
pub fn is_condition(expr: &Expr) -> bool {
    is_relation_or_chain(expr) || is_and_or(expr)
}

/// Whether `expr` is an `And` or `Or` node.
fn is_and_or(expr: &Expr) -> bool {
    matches!(expr, Expr::Node(Head::And | Head::Or, _))
}

/// If `expr` is a relation node, its head and both sides.
fn relation_parts(expr: &Expr) -> Option<(Head, &Expr, &Expr)> {
    let Expr::Node(head, children) = expr else {
        return None;
    };
    if !head.is_relation() {
        return None;
    }
    let [l, r] = children.as_slice() else {
        return None;
    };
    Some((head.clone(), l, r))
}

/// Splits a relation node into its head and both sides, consuming it; any other expression comes
/// back unchanged in the `Err`.
fn into_relation_parts(expr: Expr) -> Result<(Head, Expr, Expr), Expr> {
    let Expr::Node(head, children) = expr else {
        return Err(expr);
    };
    if !head.is_relation() {
        return Err(Expr::Node(head, children));
    }
    match <[Expr; 2]>::try_from(children) {
        Ok([l, r]) => Ok((head, l, r)),
        Err(children) => Err(Expr::Node(head, children)),
    }
}

/// The indices and heads of the direct relation children of `children`, in order.
fn relation_children(children: &[Expr]) -> Vec<(usize, Head)> {
    children
        .iter()
        .enumerate()
        .filter_map(|(i, c)| relation_parts(c).map(|(h, _, _)| (i, h)))
        .collect()
}

/// Passes a non-relation node through unchanged, rejecting it when a direct child is a
/// condition — a relation, a chain or an `and`/`or`; the first such child is at fault.
fn no_relation_child(head: Head, children: Vec<Expr>) -> Result<Expr, RelationError> {
    match children.iter().position(is_condition) {
        Some(i) => Err(RelationError {
            kind: ParseErrorKind::RelationOperand,
            child: i,
        }),
        None => Ok(Expr::Node(head, children)),
    }
}

/// The index of the first non-relation factor of `factors` whose sign is unknown (`None`) or
/// zero (`Some(Equal)`), when the product's sign is not a known non-zero one; `0` otherwise (the
/// caller only asks when it is not).
fn unknown_sign_child(factors: &[Expr]) -> usize {
    factors
        .iter()
        .position(|f| !is_relation(f) && matches!(number_sign(f), None | Some(Ordering::Equal)))
        .unwrap_or(0)
}

/// The relation head after scaling both sides by a factor of sign `sign`: `=` allows any factor;
/// an inequality or `≠` needs a known non-zero sign, and a negative one flips the direction.
fn scaled_head(head: Head, sign: Option<Ordering>) -> Result<Head, ParseErrorKind> {
    if head == Head::Eq {
        return Ok(head);
    }
    match sign {
        Some(Ordering::Greater) => Ok(head),
        Some(Ordering::Less) => Ok(flip(head)),
        _ => Err(ParseErrorKind::UnknownSign),
    }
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
        match into_relation_parts(term) {
            Ok((_, l, r)) => {
                lhs.push(l);
                rhs.push(r);
            }
            Err(term) => {
                lhs.push(term.clone());
                rhs.push(term);
            }
        }
    }
    (lhs, rhs)
}

/// Applies the relation `rel` to both sides of the n-ary node `op` (`Add` or `Mul`) with a
/// relation operand: splits the children with [`split_sides`] and rebuilds each side flat.
fn distribute_nary(rel: Head, op: Head, children: Vec<Expr>) -> Expr {
    let (lhs, rhs) = split_sides(children);
    build::node(
        rel,
        vec![rebuild_flat(op.clone(), lhs), rebuild_flat(op, rhs)],
    )
}

/// The sign of the product of the non-relation factors of `factors`: `Some(Greater)`/`Some(Less)`
/// for a known non-zero sign, `Some(Equal)` when a factor is zero, `None` when some factor's sign
/// is unknown.
fn factors_sign(factors: &[Expr]) -> Option<Ordering> {
    product_sign(factors.iter().filter(|f| !is_relation(f)))
}

/// The sign of the product of `factors` (see [`number_sign`]); `None` when one is unknown.
fn product_sign<'a>(factors: impl Iterator<Item = &'a Expr>) -> Option<Ordering> {
    factors
        .map(number_sign)
        .try_fold(Ordering::Greater, |sign, f| Some(times(sign, f?)))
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
        Expr::Node(Head::Mul, factors) => product_sign(factors.iter()),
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

/// Splices same-head children into `terms` and builds the flat n-ary node `head` over them
/// (normal form keeps `Add` and `Mul` flat); a single term is returned unchanged.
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
