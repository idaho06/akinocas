//! The conditions of the piecewise calls in an answer symplex returned, tidied in one place
//! before presentation. symplex states a region in its own boolean form — a condition on a
//! ratio `y` reads `x - 1 /= 1` in the user's variable, a disjunction of a strict inequality
//! with the same sides' equation stands next to the closed relation, and a part a declaration
//! already settles stays in — so [`tidy_answer`] rewrites the conditions of every `piecewise`
//! call in an answer that the request did not type, drops an unpaired final `nan` (without a
//! final value a piecewise is undefined where no condition holds, the same meaning) and
//! resolves a call whose conditions all hold to its first value. [`tidy`] rewrites one
//! condition. A condition that occurs in the request is the user's and keeps its text, even
//! where the operation rewrites the values around it.

use acas_engine::EvalSettings;
use acas_expr::build::sym;
use acas_expr::{Expr, Head};
use num_bigint::Sign;
use symplex::expr::Ex;

use crate::context::{declared_context, free_names, from_ex, to_ex};
use crate::present::{is_zero, present};

use super::check::{self, Verdict};
use super::piecewise::is_piecewise_head;
use super::simplify::{numeric_value, rational_literal};

/// The condition `condition` tidied. An `and`/`or` drops a repeated part and a part the
/// declarations settle — a part of an `and` that always holds, a part of an `or` that never
/// holds, decided by Check ([`check::decide`]) — and an `or` merges a strict inequality with
/// the equation of the same sides into the closed relation. One part left is the condition
/// itself; nothing left keeps the condition as it is, since no condition node says "true" or
/// "false". A relation reads `abs(u) > 0` as `u /= 0`, a `=` or `/=` linear in one variable
/// with a number on the other side is solved for that variable, an order relation against 0
/// drops a positive constant factor of its other side, and an order relation linear in one
/// variable with numbers otherwise is solved for that variable. A chain and any other
/// expression keep their form.
pub(crate) fn tidy(condition: &Expr, settings: &EvalSettings) -> Expr {
    match condition {
        Expr::Node(head @ (Head::And | Head::Or), children) => {
            let parts = if *head == Head::Or {
                merge_or(children)
            } else {
                children.clone()
            };
            let mut distinct: Vec<Expr> = Vec::with_capacity(parts.len());
            for part in parts.iter().map(|part| tidy(part, settings)) {
                if !distinct.contains(&part) {
                    distinct.push(part);
                }
            }
            let kept: Vec<Expr> = distinct
                .into_iter()
                .filter(|part| !decided_part(part, head, settings))
                .collect();
            match kept.as_slice() {
                [] => condition.clone(),
                [only] => only.clone(),
                _ => Expr::Node(head.clone(), kept),
            }
        }
        Expr::Node(head, children) if head.is_relation() && children.len() == 2 => {
            tidy_relation(condition, head, &children[0], &children[1], settings)
        }
        _ => condition.clone(),
    }
}

/// The answer with the conditions of its `piecewise` calls tidied (see [`tidy`]). A condition
/// that occurs in `input` keeps its text — what the user typed is not the engine's to rewrite.
/// Of a call whose conditions are all the engine's own, the first value replaces the call when
/// they all hold under the request's declarations, and an unpaired final `nan` drops out.
pub(crate) fn tidy_answer(answer: &Expr, input: &Expr, settings: &EvalSettings) -> Expr {
    let Expr::Node(head, args) = answer else {
        return answer.clone();
    };
    if is_piecewise_head(head) {
        return tidy_piecewise(head, args, input, settings);
    }
    Expr::Node(
        head.clone(),
        args.iter()
            .map(|arg| tidy_answer(arg, input, settings))
            .collect(),
    )
}

/// One `piecewise` call of an answer: every value walked by [`tidy_answer`], every condition
/// the user did not type tidied. All conditions holding selects the first value — the first
/// true condition selects it whatever the later cases say — and an unpaired final `nan` drops
/// out; a call with a typed condition gets neither.
fn tidy_piecewise(head: &Head, args: &[Expr], input: &Expr, settings: &EvalSettings) -> Expr {
    let typed = |condition: &Expr| input.any(|node| node == condition);
    let (pairs, otherwise) = args.as_chunks::<2>();
    let mut rebuilt = Vec::with_capacity(args.len());
    let mut conditions = Vec::with_capacity(pairs.len());
    let mut own = !pairs.is_empty();
    for [value, condition] in pairs {
        rebuilt.push(tidy_answer(value, input, settings));
        let is_typed = typed(condition);
        own &= !is_typed;
        let condition = if is_typed {
            condition.clone()
        } else {
            tidy(condition, settings)
        };
        conditions.push(condition.clone());
        rebuilt.push(condition);
    }
    if own
        && conditions
            .iter()
            .all(|condition| matches!(check::decide(condition, settings), Ok(Verdict::True)))
        && let Some(first) = rebuilt.first()
    {
        return first.clone();
    }
    let otherwise = match otherwise {
        [Expr::Sym(name)] if own && name.as_str() == "nan" => &[][..],
        rest => rest,
    };
    rebuilt.extend(
        otherwise
            .iter()
            .map(|value| tidy_answer(value, input, settings)),
    );
    Expr::Node(head.clone(), rebuilt)
}

/// One relation tidied: `abs(u) > 0` reads `u /= 0`, a `=` or `/=` linear in one variable
/// with a number on the other side is solved for that variable (see [`solve_linear`]), and an
/// order relation drops a positive constant factor against 0 (see [`drop_positive_factor`])
/// or, linear in one variable with numbers otherwise, is solved for that variable (see
/// [`solve_linear_order`]), each re-tried on the result until neither applies.
fn tidy_relation(
    relation: &Expr,
    head: &Head,
    lhs: &Expr,
    rhs: &Expr,
    settings: &EvalSettings,
) -> Expr {
    if *head == Head::Gt
        && is_zero(rhs)
        && let Expr::Node(Head::Fn(name), args) = lhs
        && name.as_str() == "abs"
        && let [u] = args.as_slice()
    {
        return Expr::Node(Head::Ne, vec![u.clone(), rhs.clone()]);
    }
    if matches!(head, Head::Eq | Head::Ne)
        && let Some(solved) = solve_linear(relation, settings)
    {
        return solved;
    }
    if !matches!(head, Head::Lt | Head::Le | Head::Gt | Head::Ge) {
        return relation.clone();
    }
    let mut current = relation.clone();
    loop {
        let Expr::Node(head, children) = &current else {
            return current;
        };
        let [lhs, rhs] = children.as_slice() else {
            return current;
        };
        let next = drop_positive_factor(head, lhs, rhs, settings)
            .or_else(|| solve_linear_order(head, lhs, rhs, settings));
        match next {
            Some(next) if next != current => current = next,
            _ => return current,
        }
    }
}

/// An order relation against 0 whose other side holds a positive constant factor, with the
/// factor dropped: `T/(2*pi) >= 0` reads `T >= 0` and `T^2/(2*pi) >= 0` reads `T^2 >= 0`.
/// The factor is the part of the side no free variable of the side occurs in (see symplex's
/// `separate_vars`), and it drops only when its sign is proved positive: a factor of unknown
/// sign (`b*T >= 0`) keeps the relation as it is, and a negative one is left to
/// [`solve_linear_order`], which turns the relation around. `None` for any other relation.
fn drop_positive_factor(
    head: &Head,
    lhs: &Expr,
    rhs: &Expr,
    settings: &EvalSettings,
) -> Option<Expr> {
    let (side, zero_right) = if is_zero(rhs) {
        (lhs, true)
    } else if is_zero(lhs) {
        (rhs, false)
    } else {
        return None;
    };
    let names = free_names(side);
    if names.is_empty() {
        return None;
    }
    let ctx = declared_context(
        &Expr::Node(head.clone(), vec![lhs.clone(), rhs.clone()]),
        settings,
    )
    .ok()?;
    let side_ex = to_ex(&ctx, side).ok()?.simplify();
    let vars: Vec<_> = names.iter().map(|name| ctx.symbol(name)).collect();
    let refs: Vec<&Ex> = vars.iter().collect();
    let mut constant: Option<Ex> = None;
    let mut rest: Vec<Ex> = Vec::new();
    for (deps, product) in side_ex.separate_vars(&refs) {
        if deps.is_empty() {
            constant = Some(match constant {
                Some(factor) => factor * product,
                None => product,
            });
        } else {
            rest.push(product);
        }
    }
    let constant = constant?;
    if rest.is_empty() || constant.is_positive() != Some(true) {
        return None;
    }
    let rest = rest.into_iter().reduce(|a, b| a * b)?;
    let side = present(from_ex(&rest).ok()?);
    Some(if zero_right {
        Expr::Node(head.clone(), vec![side, rhs.clone()])
    } else {
        Expr::Node(head.clone(), vec![lhs.clone(), side])
    })
}

/// An order relation linear in one variable with numbers otherwise, solved for that variable
/// when the sign of its coefficient is known: `1/180*a*pi >= -1/2*pi` reads `a >= -90`, and a
/// negative coefficient turns the relation around (`-2*x >= 4` reads `x <= -2`). Numbers
/// include the constants (`pi`, `e`), each coefficient must hold no free variable, and the
/// variable is a plain name — an arbitrary constant or an integer parameter (`@1`, `@n1`)
/// stands for values rather than for one, so a condition on it keeps its form. A relation
/// already holding the bare variable on one side keeps its form. `None` for any other
/// relation.
fn solve_linear_order(
    head: &Head,
    lhs: &Expr,
    rhs: &Expr,
    settings: &EvalSettings,
) -> Option<Expr> {
    if matches!(lhs, Expr::Sym(_)) || matches!(rhs, Expr::Sym(_)) {
        return None;
    }
    let relation = Expr::Node(head.clone(), vec![lhs.clone(), rhs.clone()]);
    let names = free_names(&relation);
    if names.len() != 1 {
        return None;
    }
    let name = *names.iter().next()?;
    if name.starts_with('@') {
        return None;
    }
    let ctx = declared_context(&relation, settings).ok()?;
    let var = ctx.symbol(name);
    let difference = (to_ex(&ctx, lhs).ok()? - to_ex(&ctx, rhs).ok()?).simplify();
    let coeffs = difference.coeffs(&var)?;
    let [constant, linear] = coeffs.as_slice() else {
        return None;
    };
    if !constant.is_constant() || !linear.is_constant() || linear.is_zero_structural() {
        return None;
    }
    let head = if linear.is_positive() == Some(true) {
        head.clone()
    } else if linear.is_negative() == Some(true) {
        mirrored(head)?
    } else {
        return None;
    };
    let solution = (-constant.clone() / linear.clone()).simplify();
    let solution = present(from_ex(&solution).ok()?);
    Some(Expr::Node(head, vec![sym(name), solution]))
}

/// The order relation with its direction turned around, for a negative coefficient.
fn mirrored(head: &Head) -> Option<Head> {
    Some(match head {
        Head::Lt => Head::Gt,
        Head::Le => Head::Ge,
        Head::Gt => Head::Lt,
        Head::Ge => Head::Le,
        _ => return None,
    })
}

/// A `=` or `/=` linear in one variable with a number on the other side, solved for that
/// variable: `x - 1 /= 1` reads `x /= 2` and `-x /= 1` reads `x /= -1`. The variable is a plain
/// name — an arbitrary constant or an integer parameter (`@1`, `@n1`) stands for values rather
/// than for one, so a condition on it keeps its form. `None` for any other relation.
fn solve_linear(relation: &Expr, settings: &EvalSettings) -> Option<Expr> {
    let Expr::Node(head @ (Head::Eq | Head::Ne), children) = relation else {
        return None;
    };
    let [lhs, rhs] = children.as_slice() else {
        return None;
    };
    // One side holds exactly one variable, the other side a number.
    let lhs_names = free_names(lhs);
    let rhs_names = free_names(rhs);
    let (side, number, name) = if lhs_names.len() == 1 && rhs_names.is_empty() {
        (lhs, rhs, *lhs_names.iter().next()?)
    } else if rhs_names.len() == 1 && lhs_names.is_empty() {
        (rhs, lhs, *rhs_names.iter().next()?)
    } else {
        return None;
    };
    if name.starts_with('@') {
        return None;
    }
    numeric_value(number)?;
    // `side - number = 0` is linear in the variable, so its one root is `-c₀ / c₁`.
    let ctx = declared_context(relation, settings).ok()?;
    let var = ctx.symbol(name);
    let difference = (to_ex(&ctx, side).ok()? - to_ex(&ctx, number).ok()?).simplify();
    let coeffs = difference.coeffs(&var)?;
    let [constant, linear] = coeffs.as_slice() else {
        return None;
    };
    let constant = constant.as_rational()?;
    let linear = linear.as_rational()?;
    if linear.numer().sign() == Sign::NoSign {
        return None;
    }
    let solution = -constant / linear;
    Some(Expr::Node(
        head.clone(),
        vec![sym(name), rational_literal(&solution)],
    ))
}

/// The parts of an `or` with a strict inequality and the equation of the same sides merged
/// into the closed relation: `a > b or a = b` reads `a >= b`, likewise `<`, the equation's
/// sides in either order and further parts kept in place.
fn merge_or(parts: &[Expr]) -> Vec<Expr> {
    let mut consumed = vec![false; parts.len()];
    let mut merged = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        if consumed[index] {
            continue;
        }
        if let Expr::Node(head @ (Head::Gt | Head::Lt), sides) = part
            && let [a, b] = sides.as_slice()
        {
            let mut found = false;
            for (other, candidate) in parts.iter().enumerate().skip(index + 1) {
                if !consumed[other] && same_sides(candidate, a, b) {
                    consumed[other] = true;
                    found = true;
                }
            }
            if found {
                let closed = if *head == Head::Gt {
                    Head::Ge
                } else {
                    Head::Le
                };
                merged.push(Expr::Node(closed, vec![a.clone(), b.clone()]));
                continue;
            }
        }
        merged.push(part.clone());
    }
    merged
}

/// Whether `candidate` is the equation of the sides `a` and `b`, in either order.
fn same_sides(candidate: &Expr, a: &Expr, b: &Expr) -> bool {
    matches!(candidate, Expr::Node(Head::Eq, sides) if matches!(sides.as_slice(), [x, y] if (x == a && y == b) || (x == b && y == a)))
}

/// Whether a part of an `and`/`or` drops out: a part of an `and` that always holds and a part
/// of an `or` that never holds, decided by Check under the request's declarations. An
/// undecided part, and a part Check refuses, stays.
fn decided_part(part: &Expr, head: &Head, settings: &EvalSettings) -> bool {
    match check::decide(part, settings) {
        Ok(Verdict::True) => *head == Head::And,
        Ok(Verdict::False) => *head == Head::Or,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use acas_engine::{Assumption, EvalSettings};
    use acas_expr::build::{func, int, sym};
    use acas_expr::{Expr, parse_canonical, print_canonical};

    use super::{tidy, tidy_answer};

    fn parsed(text: &str) -> Expr {
        parse_canonical(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    fn settings(assumptions: &[&str]) -> EvalSettings {
        EvalSettings {
            assumptions: assumptions
                .iter()
                .map(|text| Assumption::parse(text).expect("assumption"))
                .collect(),
            ..EvalSettings::default()
        }
    }

    #[test]
    fn a_condition_is_made_short() {
        for (condition, expected) in [
            ("y > 0 or y = 0", "y >= 0"),
            ("y < 0 or y = 0", "y <= 0"),
            ("abs(floor(y)) > 0", "floor(y) /= 0"),
            ("x - 1 /= 1", "x /= 2"),
            ("-x /= 1", "x /= -1"),
            ("x > 0 and x > 0", "x > 0"),
        ] {
            let got = tidy(&parsed(condition), &settings(&[]));
            assert_eq!(print_canonical(&got), expected, "{condition}");
        }
    }

    #[test]
    fn a_part_that_always_holds_drops_out() {
        let got = tidy(&parsed("abs(x) <= 1 and x^2 /= -1"), &settings(&[]));
        assert_eq!(print_canonical(&got), "abs(x) <= 1");
    }

    #[test]
    fn a_final_nan_of_an_engine_piecewise_drops_out() {
        let answer = func(
            "piecewise",
            vec![int(0), parsed("y > 0 or y = 0"), sym("nan")],
        );
        let got = tidy_answer(&answer, &parsed("0*0^y"), &settings(&[]));
        assert_eq!(print_canonical(&got), "piecewise(0, y >= 0)");
    }

    #[test]
    fn a_typed_condition_keeps_its_text() {
        let input = parsed("piecewise(x + x, x - 1 /= 1, nan)");
        let answer = parsed("piecewise(2*x, x - 1 /= 1, nan)");
        assert_eq!(tidy_answer(&answer, &input, &settings(&[])), answer);
    }
}
