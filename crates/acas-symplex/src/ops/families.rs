//! Merges the solution families of a periodic equation before they are presented.
//!
//! Two families linear in the integer parameter with the same period `a` merge when their
//! offsets differ by a rational multiple `q` of `a`: `q` an integer makes them the same
//! family, so the second drops out; `2*q` an integer makes one family of period `a/2` whose
//! offset is the one of the two with the smaller absolute value, the positive one on a tie.
//! Any other `q` — a third of a period, say — keeps both. Merging repeats until a full pass
//! changes nothing, a merged family taking the place of the first of the two, so the order is
//! otherwise kept. A constant solution `c` with `(c - b)/a` an integer for some linear family
//! `a*n + b` drops out as already covered.
//!
//! Its invariants: only families linear in the parameter merge — a family that is not linear
//! (`1/(2*pi*@n1)`) and a constant no family covers stay as they are — and merging never
//! changes the solution set, only its presentation.

use std::cmp::Ordering;

use num_bigint::BigInt;
use symplex::expr::Ex;

/// One cleaned family value, classified by its shape in the integer parameter.
enum Family {
    /// A constant solution: the value does not contain the parameter.
    Constant,
    /// A linear family `a*n + b` in the parameter `n`.
    Linear { a: Ex, b: Ex },
    /// A family that is not linear in the parameter: it never merges.
    Other,
}

/// Classifies one cleaned family value: a constant when it does not contain the parameter, a
/// linear family `a*n + b` when it is a polynomial of degree one in the parameter, anything
/// else as not linear.
fn classify(value: &Ex, param: &Ex) -> Family {
    if !value.contains(param) {
        return Family::Constant;
    }
    match value.coeffs(param) {
        Some(coeffs) if coeffs.len() == 2 => Family::Linear {
            b: coeffs[0].clone(),
            a: coeffs[1].clone(),
        },
        _ => Family::Other,
    }
}

/// What merging two linear families with the same period gives.
enum Merge {
    /// `q` is an integer: the second family repeats the first, it drops out.
    DropSecond,
    /// `2*q` is an integer: one family of half the period replaces the first.
    ReplaceFirst(Ex),
}

/// Whether two cleaned coefficients are the same value: structurally equal, or their
/// difference simplifies to zero.
fn same_value(x: &Ex, y: &Ex) -> bool {
    x == y || (x - y).simplify().ratsimp().is_zero_structural()
}

/// The merge of two linear families with the same period `a` and offsets `b1`, `b2`, when the
/// rule merges them: `q = (b2 - b1)/a` simplifies to a rational number that is an integer
/// (the same family, the second drops out) or a half-integer (one family of period `a/2`
/// whose offset is the smaller in absolute value, the positive one on a tie). Any other `q`
/// keeps both.
fn merge_pair(a: &Ex, b1: &Ex, b2: &Ex, param: &Ex) -> Option<Merge> {
    let q = ((b2 - b1) / a).simplify().ratsimp();
    let r = q.as_rational()?;
    if r.is_integer() {
        return Some(Merge::DropSecond);
    }
    // `q` in lowest terms is not an integer; `2*q` is one exactly when the denominator is 2.
    if r.denom() != &BigInt::from(2) {
        return None;
    }
    let half_a = (a / 2).simplify().ratsimp();
    let b = smaller_abs_offset(b1, b2);
    let merged = (param * &half_a + &b).simplify().ratsimp();
    Some(Merge::ReplaceFirst(merged))
}

/// The offset of the two with the smaller absolute value, compared numerically; the positive
/// one on a tie or when the comparison is undecided.
fn smaller_abs_offset(b1: &Ex, b2: &Ex) -> Ex {
    let zero = b1.context().int(0);
    match b1.abs().compare_numeric(&b2.abs()) {
        Some(Ordering::Less) => b1.clone(),
        Some(Ordering::Greater) => b2.clone(),
        _ => match b1.compare_numeric(&zero) {
            Some(Ordering::Less) => b2.clone(),
            _ => b1.clone(),
        },
    }
}

/// Merges the cleaned family values of a periodic equation (see the module doc). `param` is
/// the integer parameter the families are presented in; every value is already cleaned
/// (`simplify().ratsimp()`).
pub(crate) fn merge(values: Vec<Ex>, param: &Ex) -> Vec<Ex> {
    let mut families: Vec<(Ex, Family)> = values
        .into_iter()
        .map(|value| {
            let family = classify(&value, param);
            (value, family)
        })
        .collect();

    // Merge pairs until a full pass changes nothing; a merged family takes the place of the
    // first of the two, so the order is otherwise kept.
    loop {
        let mut changed = false;
        'pairs: for i in 0..families.len() {
            let Family::Linear { a: a_i, b: b_i } = &families[i].1 else {
                continue;
            };
            for j in (i + 1)..families.len() {
                let Family::Linear { a: a_j, b: b_j } = &families[j].1 else {
                    continue;
                };
                if !same_value(a_i, a_j) {
                    continue;
                }
                match merge_pair(a_i, b_i, b_j, param) {
                    Some(Merge::DropSecond) => {
                        families.remove(j);
                        changed = true;
                        break 'pairs;
                    }
                    Some(Merge::ReplaceFirst(merged)) => {
                        let family = classify(&merged, param);
                        families[i] = (merged, family);
                        families.remove(j);
                        changed = true;
                        break 'pairs;
                    }
                    None => {}
                }
            }
        }
        if !changed {
            break;
        }
    }

    // Drop a constant solution a linear family already covers: `(c - b)/a` an integer.
    let linears: Vec<(Ex, Ex)> = families
        .iter()
        .filter_map(|(_, family)| match family {
            Family::Linear { a, b } => Some((a.clone(), b.clone())),
            _ => None,
        })
        .collect();
    families.retain(|(value, family)| {
        if !matches!(family, Family::Constant) {
            return true;
        }
        !linears.iter().any(|(a, b)| {
            let q = ((value - b) / a).simplify().ratsimp();
            q.as_rational().is_some_and(|r| r.is_integer())
        })
    });

    families.into_iter().map(|(value, _)| value).collect()
}
