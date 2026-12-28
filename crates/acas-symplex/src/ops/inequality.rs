//! Solve of an inequality in one unknown: symplex's sign-chart solution of `l - r` against 0,
//! cut by the domain conditions of the typed expression and by the whole declared range of the
//! unknown, one result entry per piece of the solution set, ascending — an inequality symplex
//! leaves unevaluated but that is linear in the unknown gets a symbolic linear answer, anything
//! else is echoed as typed. The set computation — the context with its declarations, one
//! relation's solution set, the domain and range cuts — is shared with
//! [`super::inequality_system`].

use acas_engine::{EngineError, EngineOutput, EngineResponse, EvalSettings};
use acas_expr::build::{div, func, mul, node, sym};
use acas_expr::{Expr, Head, Name};
use num_bigint::Sign;
use symplex::assumptions::Assumption;
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};
use symplex::{Interval, IntervalKind};

use crate::context::{
    declare, declare_forced, declared_in_request, free_names, from_ex, new_context, to_ex,
};
use crate::present::{infinity, present};

use super::conditions::{self, Condition, Kind};
use super::declared::{Declared, could_not_check_domain, range_relation};
use super::simplify::joined_options;
use super::solve::{no_solutions, solution_entry, unknown_of};

/// The context for solving relations in `unknown`: a fresh context where the unknown is real
/// whatever the domain setting says, unless the request declares it itself (positive,
/// integer, …), and every other name keeps its request declaration (default per domain).
pub(crate) fn relation_context(
    expr: &Expr,
    unknown: &str,
    settings: &EvalSettings,
) -> Result<Context, EngineError> {
    let ctx = new_context();
    if declared_in_request(unknown, settings) {
        declare(&ctx, expr, settings)?;
    } else {
        declare_forced(&ctx, expr, settings, unknown, &[Assumption::Real])?;
    }
    Ok(ctx)
}

/// The solution set of `f rel 0` in `var`, as symplex computes it for the inequality head
/// `head` — `solve_lt`/`solve_le`/`solve_gt`/`solve_ge`. symplex honours only the sign of
/// the unknown's declaration, so the solution set is cut by the whole declared range later
/// (see [`cut_pieces`]).
pub(crate) fn relation_set(f: &Ex, var: &Ex, head: &Head) -> Result<SetEx, EngineError> {
    Ok(match head {
        Head::Lt => f.solve_lt(var),
        Head::Le => f.solve_le(var),
        Head::Gt => f.solve_gt(var),
        Head::Ge => f.solve_ge(var),
        _ => {
            return Err(EngineError::Internal(
                "solve: not an inequality head".into(),
            ));
        }
    })
}

/// The domain conditions of the typed expression as sets to cut the solution set by, and the
/// warning when one could not be listed. An inequality is read over the reals, so both
/// condition classes apply, declared or not (see [`condition_sets`]).
pub(crate) fn domain_sets(
    expr: &Expr,
    ctx: &Context,
    var: &Ex,
    unknown: &str,
) -> Result<(Vec<SetEx>, Option<String>), EngineError> {
    let collected = conditions::of(expr);
    condition_sets(
        collected.real.iter().chain(collected.defined.iter()),
        ctx,
        var,
        unknown,
    )
}

/// The given conditions as sets to cut a solution set by, and the warning when one could not
/// be listed: each condition whose argument holds the unknown gives a set when symplex can
/// list it as intervals — `> 0` for a positive argument, `>= 0` for a non-negative one, the
/// reals without its zeros for a nonzero one. A condition on parameters alone says nothing
/// about the solutions and is ignored; one symplex cannot list is skipped and reported, so
/// the answer keeps its pieces with a warning rather than turning into an echo.
pub(crate) fn condition_sets<'a>(
    conditions: impl Iterator<Item = &'a Condition>,
    ctx: &Context,
    var: &Ex,
    unknown: &str,
) -> Result<(Vec<SetEx>, Option<String>), EngineError> {
    let mut sets = Vec::new();
    let mut skipped = false;
    for condition in conditions {
        if !free_names(&condition.argument).contains(unknown) {
            continue;
        }
        let Ok(argument) = to_ex(ctx, &condition.argument) else {
            skipped = true;
            continue;
        };
        let set = match condition.kind {
            Kind::Positive => relation_set(&argument, var, &Head::Gt)?,
            Kind::NonNegative => relation_set(&argument, var, &Head::Ge)?,
            Kind::NonZero => ctx.reals().difference(&argument.solve_as_set(var)),
        };
        let set = set.simplify();
        if set.has_unevaluated() || set.as_intervals().is_none() {
            skipped = true;
            continue;
        }
        sets.push(set);
    }
    let warning = skipped.then(could_not_check_domain);
    Ok((sets, warning))
}

/// The intersection of `base` with each of `sets`, simplified: one solution set cut by every
/// other.
pub(crate) fn intersect_all(base: SetEx, sets: &[SetEx]) -> SetEx {
    let mut combined = base;
    for set in sets {
        combined = combined.intersection(set);
    }
    combined.simplify()
}

/// Whether `expr` imposes a domain condition on the unknown.
fn has_conditions(expr: &Expr, unknown: &str) -> bool {
    let collected = conditions::of(expr);
    collected
        .real
        .iter()
        .chain(&collected.defined)
        .any(|condition| free_names(&condition.argument).contains(unknown))
}

/// `set` cut by the domain sets, with `warning`. A cut that leaves no intervals where `set`
/// has them — a parameter can do that — is not applied, and the warning says the domain is
/// unchecked: the domain never turns an answer into an echo.
pub(crate) fn cut_by_domain(
    set: SetEx,
    cuts: &[SetEx],
    warning: Option<String>,
) -> (SetEx, Option<String>) {
    let cut = intersect_all(set.clone(), cuts);
    let lost =
        (cut.has_unevaluated() || cut.as_intervals().is_none()) && set.as_intervals().is_some();
    if lost {
        (set, Some(could_not_check_domain()))
    } else {
        (cut, warning)
    }
}

/// The outcome of cutting a solution set by the declared range of the unknown.
pub(crate) enum SetPieces {
    /// The interval pieces of the set, ascending, and the warning that goes with them —
    /// `None` when the declared range was cut into the answer, the could-not-check warning
    /// when the range could not be applied and the set's own intervals stand.
    Pieces(Vec<Interval<Ex>>, Option<String>),
    /// The set has unevaluated parts or is not an interval union (a `ConditionSet`, an
    /// `ImageSet`), so no pieces can be drawn from it; the warning a fallback answer
    /// carries.
    Unevaluated(Option<String>),
}

/// The pieces of a solution set cut by the declared range of the unknown (see
/// [`SetPieces`]). `set` is the relation's solution set, or the intersection of several.
pub(crate) fn cut_pieces(set: &SetEx, declaration: Option<&Declared>, ctx: &Context) -> SetPieces {
    // The warning of an answer given without the declared range cut into it, built only
    // where such an answer goes out.
    let unchecked = || declaration.and_then(Declared::could_not_check_warning);
    // A set symplex leaves unevaluated has no pieces.
    if set.has_unevaluated() {
        return SetPieces::Unevaluated(unchecked());
    }
    let cut = declaration.and_then(|declared| {
        let range = declared.interval(ctx)?;
        let cut = set.intersection(&range).simplify();
        (!cut.has_unevaluated()).then(|| cut.as_intervals())?
    });
    match cut {
        Some(pieces) => SetPieces::Pieces(pieces, None),
        None => match set.as_intervals() {
            Some(pieces) => SetPieces::Pieces(pieces, unchecked()),
            None => SetPieces::Unevaluated(unchecked()),
        },
    }
}

/// Solves one inequality `l < r`, `l <= r`, `l > r` or `l >= r` for the unknown — the one
/// targeted variable (see [`unknown_of`]) — as `l - r` against 0 with the same direction, over
/// the reals: symplex's `solve_lt`/`solve_le`/`solve_gt`/`solve_ge` honour only the sign of the
/// unknown's declaration, so the solution set is cut by the domain conditions of the typed
/// expression (see [`domain_sets`]) and by the whole declared range.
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
/// [`Declared::could_not_check_warning`]); a domain condition symplex cannot list is skipped
/// with the domain warning (see [`domain_sets`]); the echo carries none.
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
    let ctx = relation_context(expr, unknown, settings)?;
    let f = to_ex(&ctx, l)? - to_ex(&ctx, r)?;
    let var = ctx.symbol(unknown);
    let set = relation_set(&f, &var, head)?;
    let declaration = Declared::of(settings, unknown);
    // The domain conditions cut the set before the declared range does; an unevaluated set
    // takes no cut, so the fallback answer says that its domain is unchecked.
    let (set, domain_warning) = if set.has_unevaluated() {
        let unchecked = has_conditions(expr, unknown).then(could_not_check_domain);
        (set, unchecked)
    } else {
        let (cuts, domain_warning) = domain_sets(expr, &ctx, &var, unknown)?;
        cut_by_domain(set, &cuts, domain_warning)
    };
    match cut_pieces(&set, declaration.as_ref(), &ctx) {
        SetPieces::Pieces(pieces, warning) => {
            let warning = joined_options([warning, domain_warning]);
            pieces_answer(unknown, &pieces, warning, &ctx)
        }
        SetPieces::Unevaluated(warning) => {
            let warning = joined_options([warning, domain_warning]);
            linear_or_echo(expr, &f, &var, unknown, head.clone(), warning)
        }
    }
}

/// One result entry for one interval piece of the solution set: both ends infinite is every
/// value of the unknown (`x = @1`), only the lower end infinite a half line below (`x < u` or
/// `x <= u`), only the upper end infinite one above (`x > l` or `x >= l`), a point an equation
/// (`x = l`), anything else a chained relation (`l < x < u`, closed ends per the piece's kind).
pub(crate) fn piece_entry(
    unknown: &str,
    piece: &Interval<Ex>,
    ctx: &Context,
) -> Result<Expr, EngineError> {
    let x = sym(unknown);
    // A closed end of the piece belongs to the set: Closed at both ends, RightOpen at the
    // lower one, LeftOpen at the upper one.
    let lower_closed = matches!(piece.kind, IntervalKind::Closed | IntervalKind::RightOpen);
    let upper_closed = matches!(piece.kind, IntervalKind::Closed | IntervalKind::LeftOpen);
    let lo = end(&piece.lower)?;
    let hi = end(&piece.upper)?;
    let lower = (!matches!(infinity(&lo), Some(Sign::Minus))).then_some((lo, lower_closed));
    let upper = (!matches!(infinity(&hi), Some(Sign::Plus))).then_some((hi, upper_closed));
    if lower.is_some() && upper.is_some() && piece.lower == piece.upper {
        return solution_entry(unknown, &piece.lower);
    }
    match range_relation(x, lower, upper) {
        Some(relation) => Ok(relation),
        None => solution_entry(unknown, &ctx.symbol("@1")),
    }
}

/// The answer of a solution set cut into `pieces`: the empty set gives the "No solutions
/// found" note (see [`no_solutions`]), otherwise one result entry per piece, ascending (see
/// [`piece_entry`]), with the warning the cut carries.
pub(crate) fn pieces_answer(
    unknown: &str,
    pieces: &[Interval<Ex>],
    warning: Option<String>,
    ctx: &Context,
) -> EngineResponse {
    if pieces.is_empty() {
        return no_solutions();
    }
    let results = pieces
        .iter()
        .map(|piece| piece_entry(unknown, piece, ctx))
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(EngineOutput {
        results,
        note: None,
        warning,
    })
}

/// One interval end converted back and presented.
fn end(e: &Ex) -> Result<Expr, EngineError> {
    Ok(present(from_ex(e)?))
}

/// The relation echoed as typed: one result, no rewriting, no note.
pub(crate) fn echo(expr: &Expr) -> EngineResponse {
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
