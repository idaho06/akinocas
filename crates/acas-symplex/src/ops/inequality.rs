//! Solve of an inequality in one unknown: symplex's sign-chart solution of `l - r` against 0,
//! cut by the whole declared range of the unknown, one result entry per piece of the solution
//! set, ascending — an inequality symplex leaves unevaluated but that is linear in the unknown
//! gets a symbolic linear answer, anything else is echoed as typed.

use acas_engine::{EngineError, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::build::{div, func, mul, node, sym};
use acas_expr::{ChainKind, Expr, Head, Name};
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::expr::Ex;
use symplex::{Interval, IntervalKind};

use crate::context::{declare, declare_forced, declared_in_request, from_ex, new_context, to_ex};
use crate::present::{infinity, present};

use super::declared::Declared;
use super::solve::{no_solutions, solution_entry, unknown_of};

/// Solves one inequality `l < r`, `l <= r`, `l > r` or `l >= r` for the unknown — the one
/// targeted variable (see [`unknown_of`]) — as `l - r` against 0 with the same direction, over
/// the reals: symplex's `solve_lt`/`solve_le`/`solve_gt`/`solve_ge` honour only the sign of the
/// unknown's declaration, so the solution set is cut by the whole declared range.
///
/// The unknown is solved over the real line whatever the domain setting: with no declaration
/// of its own in the request it is forced real, with one (positive, integer, …) it keeps it;
/// every other name keeps its request declaration (default per domain). Each interval piece of
/// the solution set gives one result entry (see [`piece_entry`]); the empty set gives an empty
/// result with the "No solutions found" note. A set symplex could not solve — a `ConditionSet`,
/// or an `ImageSet` for a periodic case — first gets the symbolic linear attempt (see
/// [`linear_or_echo`]), and echoes the inequality as typed when that does not apply (see
/// [`echo`]). An answer given without the range cut into it warns that not every solution was
/// checked against it, when the declaration narrows the unknown (see
/// [`Declared::could_not_check_warning`]); the echo carries none.
pub(crate) fn solve_inequality(
    expr: &Expr,
    vars: &[Name],
    settings: &EvalSettings,
) -> EngineResponse {
    let Expr::Node(head, children) = expr else {
        return Err(EngineError::Internal(
            "solve: an inequality is a relation node".into(),
        ));
    };
    let [l, r] = children.as_slice() else {
        return Err(EngineError::Internal(
            "solve: an inequality has two sides".into(),
        ));
    };
    let unknown = unknown_of(expr, vars)?;
    let ctx = new_context();
    // The unknown is real whatever the domain setting says, unless the request declares it
    // itself; every other name keeps its request declaration (default per domain).
    if declared_in_request(unknown, settings) {
        declare(&ctx, expr, settings)?;
    } else {
        declare_forced(&ctx, expr, settings, unknown, &[Assumption::Real])?;
    }
    let f = to_ex(&ctx, l)? - to_ex(&ctx, r)?;
    let var = ctx.symbol(unknown);
    let set = match head {
        Head::Lt => f.solve_lt(&var),
        Head::Le => f.solve_le(&var),
        Head::Gt => f.solve_gt(&var),
        Head::Ge => f.solve_ge(&var),
        _ => {
            return Err(EngineError::Internal(
                "solve: not an inequality head".into(),
            ));
        }
    };
    let declaration = Declared::of(settings, unknown);
    // The warning of an answer given without the declared range cut into it.
    let unchecked = declaration
        .as_ref()
        .and_then(Declared::could_not_check_warning);
    // The pieces and whether the declared range was cut into them: a set symplex leaves
    // unevaluated has no pieces; the cut serves when it evaluates to a union of intervals,
    // the uncut pieces otherwise.
    let (pieces, applied) = if set.has_unevaluated() {
        (None, false)
    } else {
        let cut = declaration
            .as_ref()
            .and_then(|declared| declared.interval(&ctx))
            .map(|range| set.intersection(&range).simplify())
            .filter(|cut| !cut.has_unevaluated())
            .and_then(|cut| cut.as_intervals());
        let applied = cut.is_some();
        (cut.or_else(|| set.as_intervals()), applied)
    };
    let Some(pieces) = pieces else {
        return linear_or_echo(expr, &f, &var, unknown, head.clone(), unchecked);
    };
    if pieces.is_empty() {
        return no_solutions();
    }
    let results = pieces
        .iter()
        .map(|piece| piece_entry(unknown, piece, &ctx))
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(EngineOutput {
        results,
        note: None,
        warning: if applied { None } else { unchecked },
    })
}

/// One result entry for one interval piece of the solution set: both ends infinite is every
/// value of the unknown (`x = @1`), only the lower end infinite a half line below (`x < u` or
/// `x <= u`), only the upper end infinite one above (`x > l` or `x >= l`), a point an equation
/// (`x = l`), anything else a chained relation (`l < x < u`, closed ends per the piece's kind).
fn piece_entry(unknown: &str, piece: &Interval<Ex>, ctx: &Context) -> Result<Expr, EngineError> {
    let x = sym(unknown);
    // A closed end of the piece belongs to the set: Closed at both ends, RightOpen at the
    // lower one, LeftOpen at the upper one.
    let lower_closed = matches!(piece.kind, IntervalKind::Closed | IntervalKind::RightOpen);
    let upper_closed = matches!(piece.kind, IntervalKind::Closed | IntervalKind::LeftOpen);
    let lo = end(&piece.lower)?;
    let hi = end(&piece.upper)?;
    let lo_inf = infinity(&lo);
    let hi_inf = infinity(&hi);
    if matches!(lo_inf, Some(Sign::Minus)) {
        if matches!(hi_inf, Some(Sign::Plus)) {
            return solution_entry(unknown, &ctx.symbol("@1"));
        }
        return Ok(node(
            if upper_closed { Head::Le } else { Head::Lt },
            vec![x, hi],
        ));
    }
    if matches!(hi_inf, Some(Sign::Plus)) {
        return Ok(node(
            if lower_closed { Head::Ge } else { Head::Gt },
            vec![x, lo],
        ));
    }
    if piece.lower == piece.upper {
        return solution_entry(unknown, &piece.lower);
    }
    Ok(node(
        Head::Chain(ChainKind::new(lower_closed, upper_closed)),
        vec![lo, x, hi],
    ))
}

/// One interval end converted back and presented.
fn end(e: &Ex) -> Result<Expr, EngineError> {
    Ok(present(from_ex(e)?))
}

/// The inequality echoed as typed: one result, no rewriting, no note.
fn echo(expr: &Expr) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expr.clone()],
        note: None,
        warning: None,
    })
}

/// The symbolic linear attempt where symplex left the inequality unevaluated, else the echo:
/// `f rel 0` linear in the unknown answers one relation (see [`linear_entry`]) with the
/// warning, anything else echoes as typed (see [`echo`]) — an echo carries no warning.
fn linear_or_echo(
    expr: &Expr,
    f: &Ex,
    var: &Ex,
    unknown: &str,
    head: Head,
    warning: Option<String>,
) -> EngineResponse {
    let Some(entry) = linear_entry(f, var, unknown, head)? else {
        return echo(expr);
    };
    Ok(EngineOutput {
        results: vec![entry],
        note: None,
        warning,
    })
}

/// One relation entry of the symbolic linear solution of `f rel 0` in `var`: when `f` is a
/// polynomial of degree exactly 1 in `var` — `f = c*var + d`, the coefficients of [`Ex::coeffs`],
/// both free of `var` — the inequality is `c*var rel -d`, so dividing by `c` gives
/// `var rel' -d/c`. A `c` of known sign keeps the direction when positive and flips it when
/// negative (`<` to `>`, `<=` to `>=` and back): `k > 0` turns `k*x < 12` into `x < 12/k`,
/// `k < 0` into `x > 12/k`. A `c` of unknown sign keeps the direction and carries it in the
/// relation itself: `k*x < 12` answers `x*sign(k) < 12/abs(k)`. Returns `None`
/// when `f` is not linear in `var`, so the caller echoes.
fn linear_entry(f: &Ex, var: &Ex, unknown: &str, head: Head) -> Result<Option<Expr>, EngineError> {
    let f = f.simplify();
    if f.degree(var) != Some(1) {
        return Ok(None);
    }
    let Some(coeffs) = f.coeffs(var) else {
        return Ok(None);
    };
    let (Some(d), Some(c)) = (coeffs.first(), coeffs.get(1)) else {
        return Ok(None);
    };
    if c.is_zero_structural() {
        return Ok(None);
    }
    let flipped = match coefficient_sign(c) {
        CoeffSign::Positive => false,
        CoeffSign::Negative => true,
        CoeffSign::Unknown => {
            // The sign of `c` rides in the relation: `c/|c|` is `sign(c)`, so `c*x rel -d`
            // becomes `x*sign(c) rel -d/abs(c)`.
            let c_ast = present(from_ex(c)?);
            let minus_d = present(from_ex(&(-d.clone()))?);
            let left = mul(vec![sym(unknown), func("sign", vec![c_ast.clone()])]);
            let right = div(minus_d, func("abs", vec![c_ast]));
            return Ok(Some(present(node(head, vec![left, right]))));
        }
    };
    let value = present(from_ex(&((-d.clone()) / c).simplify())?);
    let head = if flipped { flip(head) } else { head };
    Ok(Some(node(head, vec![sym(unknown), value])))
}

/// The sign of the linear coefficient `c` of the unknown.
enum CoeffSign {
    /// Provably positive.
    Positive,
    /// Provably negative.
    Negative,
    /// Sign undecided.
    Unknown,
}

/// The sign of `c` (see [`CoeffSign`]): a rational number by its value, anything else by what
/// the declared assumptions prove — [`Ex::is_positive`] and [`Ex::is_negative`] read the
/// declarations of the request, so a symbol declared `k > 0` is positive.
fn coefficient_sign(c: &Ex) -> CoeffSign {
    if let Some(q) = c.as_rational() {
        return match q.numer().sign() {
            Sign::Plus => CoeffSign::Positive,
            Sign::Minus => CoeffSign::Negative,
            Sign::NoSign => CoeffSign::Unknown,
        };
    }
    if c.is_positive() == Some(true) {
        CoeffSign::Positive
    } else if c.is_negative() == Some(true) {
        CoeffSign::Negative
    } else {
        CoeffSign::Unknown
    }
}

/// The relation `head` with its direction flipped: `<` to `>`, `<=` to `>=` and back.
fn flip(head: Head) -> Head {
    match head {
        Head::Lt => Head::Gt,
        Head::Le => Head::Ge,
        Head::Gt => Head::Lt,
        Head::Ge => Head::Le,
        other => other,
    }
}
