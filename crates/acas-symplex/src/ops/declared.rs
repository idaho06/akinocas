//! The request's own declaration of an unknown, and the check that leaves the solutions
//! outside it out. Solve declares every unknown complex to find all roots; a root outside
//! what the request declares for the unknown — a range, real, integer — is left out and
//! counted in the message. The check is three-valued and never guesses: a value it cannot
//! decide stays, with a warning that says so. Values are checked in the context they were
//! computed in, so a parameter's own declaration decides a symbolic value.

use acas_engine::{Domain, EngineOutput, EngineResponse, EvalSettings, VarDomain};
use acas_expr::build::{int, node, sym};
use acas_expr::{ChainKind, Expr, Head, print_canonical};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use crate::context::{from_ex, to_ex};

use super::simplify::joined_warnings;

/// What the request declares for one unknown: the integer requirement and the optional lower
/// and upper bound, each with an open or closed end. Any entry implies real — a `Real` entry,
/// an integer entry and any bound alike — so the realness check never skips; a `complex` entry
/// lifts the filter altogether.
pub(crate) struct Declared {
    /// The unknown's name, for the range text of the messages.
    name: String,
    /// Whether the value must be an integer.
    integer: bool,
    /// The lower bound, when one is declared.
    lower: Option<Bound>,
    /// The upper bound, when one is declared.
    upper: Option<Bound>,
}

/// One bound of a declaration: the number it compares against and whether the end includes
/// it. The value keeps its declared form for the messages and converts into the context for
/// the check; a bound that does not convert is undecided, never an error.
struct Bound {
    /// The bound as declared.
    value: Expr,
    /// Whether the end is closed (`x >= c`), open otherwise (`x > c`).
    closed: bool,
}

impl Bound {
    /// One bound at `value`, closed when `closed`.
    fn at(value: Expr, closed: bool) -> Bound {
        Bound { value, closed }
    }
}

/// `x` between two ends, each its value and whether it is closed: `x > l`, `x <= u` or
/// `l < x < u`; `None` when neither end is given.
pub(crate) fn range_relation(
    x: Expr,
    lower: Option<(Expr, bool)>,
    upper: Option<(Expr, bool)>,
) -> Option<Expr> {
    Some(match (lower, upper) {
        (Some((l, l_closed)), Some((u, u_closed))) => node(
            Head::Chain(ChainKind::new(l_closed, u_closed)),
            vec![l, x, u],
        ),
        (Some((l, closed)), None) => node(if closed { Head::Ge } else { Head::Gt }, vec![x, l]),
        (None, Some((u, closed))) => node(if closed { Head::Le } else { Head::Lt }, vec![x, u]),
        (None, None) => return None,
    })
}

/// The three-valued AND of lazy `queries`: `Some(false)` at the first certainly false query
/// — the iteration stops there — `Some(true)` when all hold, `None` when any is undecided.
fn all_three(queries: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut undecided = false;
    for query in queries {
        match query {
            Some(false) => return Some(false),
            Some(true) => {}
            None => undecided = true,
        }
    }
    (!undecided).then_some(true)
}

impl Declared {
    /// The declaration of `name` in `settings`: `None` when the request declares nothing for
    /// it or declares it complex — no filter then. A later bound on the same side replaces
    /// an earlier one.
    pub(crate) fn of(settings: &EvalSettings, name: &str) -> Option<Declared> {
        let mut integer = false;
        let mut lower: Option<Bound> = None;
        let mut upper: Option<Bound> = None;
        let mut any = false;
        for assumption in &settings.assumptions {
            if assumption.var.as_str() != name {
                continue;
            }
            any = true;
            match &assumption.domain {
                VarDomain::Complex => return None,
                VarDomain::Real => {}
                VarDomain::Integer => integer = true,
                VarDomain::Positive => lower = Some(Bound::at(int(0), false)),
                VarDomain::NonNegative => lower = Some(Bound::at(int(0), true)),
                VarDomain::Negative => upper = Some(Bound::at(int(0), false)),
                VarDomain::NonPositive => upper = Some(Bound::at(int(0), true)),
                VarDomain::Above { bound, closed } => {
                    lower = Some(Bound::at(bound.clone(), *closed));
                }
                VarDomain::Below { bound, closed } => {
                    upper = Some(Bound::at(bound.clone(), *closed));
                }
            }
        }
        if !any {
            return None;
        }
        Some(Declared {
            name: name.to_owned(),
            integer,
            lower,
            upper,
        })
    }

    /// Whether the declaration narrows the unknown beyond real — a bound or an integer
    /// entry — what the one-`abs` path of solve would let symplex enforce silently, dropping
    /// roots the filter counts.
    pub(crate) fn narrows(&self) -> bool {
        self.integer || self.lower.is_some() || self.upper.is_some()
    }

    /// Whether the declaration requires integer values.
    pub(crate) fn integer(&self) -> bool {
        self.integer
    }

    /// The lower bound as declared: its value and whether the end is closed (`x >= c`), open
    /// otherwise (`x > c`); `None` when no lower bound is declared.
    pub(crate) fn lower(&self) -> Option<(&Expr, bool)> {
        self.lower
            .as_ref()
            .map(|bound| (&bound.value, bound.closed))
    }

    /// The upper bound as declared (see [`Declared::lower`]); `None` when none is declared.
    pub(crate) fn upper(&self) -> Option<(&Expr, bool)> {
        self.upper
            .as_ref()
            .map(|bound| (&bound.value, bound.closed))
    }

    /// The warning of an answer not checked against this declaration, when it narrows the
    /// unknown; `None` when it does not, so there is nothing to warn about.
    pub(crate) fn could_not_check_warning(&self) -> Option<String> {
        self.narrows().then(|| self.words().could_not_check())
    }

    /// Three-valued: `Some(false)` when one condition is certainly broken, `Some(true)` when
    /// all certainly hold, `None` when any cannot be decided — never a guess.
    pub(crate) fn allows(&self, ctx: &Context, value: &Ex) -> Option<bool> {
        // Realness first: a certainly non-real value is out even holding a family parameter.
        let real = value.is_real();
        if real == Some(false) {
            return Some(false);
        }
        // A value holding a solution family's integer parameter: its realness is decidable,
        // but no range or integer check could decide it for every value the parameter stands
        // for, so those count as undecided rather than by what the check happens to decide.
        if self.narrows() && holds_integer_parameter(value) {
            return None;
        }
        all_three(
            [real]
                .into_iter()
                .chain(self.integer.then(|| integer_value(value)))
                .chain(
                    (self.lower.is_some() || self.upper.is_some()).then(|| self.within(ctx, value)),
                ),
        )
    }

    /// The declared range as a set of `ctx`, a missing end being the matching infinity: the
    /// whole real line when no bound is declared, `None` when a bound does not convert.
    pub(crate) fn interval(&self, ctx: &Context) -> Option<SetEx> {
        let end = |bound: &Option<Bound>, missing: Ex| match bound {
            Some(bound) => to_ex(ctx, &bound.value).ok(),
            None => Some(missing),
        };
        Some(ctx.interval(
            &end(&self.lower, ctx.neg_infinity())?,
            &end(&self.upper, ctx.infinity())?,
            self.kind(),
        ))
    }

    /// The window's kind: open at each end that is declared open.
    fn kind(&self) -> IntervalKind {
        IntervalKind::from_open_ends(
            self.lower.as_ref().is_some_and(|bound| !bound.closed),
            self.upper.as_ref().is_some_and(|bound| !bound.closed),
        )
    }

    /// The declared range when both ends are declared — the bound values as declared and the
    /// window's kind, so an open end is not a solution; `None` when an end is missing.
    pub(crate) fn range(&self) -> Option<(Expr, Expr, IntervalKind)> {
        let (Some(lower), Some(upper)) = (&self.lower, &self.upper) else {
            return None;
        };
        Some((lower.value.clone(), upper.value.clone(), self.kind()))
    }

    /// The bounds check: the interval of both ends first — it decides numeric values,
    /// radicals and `RootOf` roots — and when it cannot decide, each bound by the sign of
    /// the difference, so `sqrt(a)` with `a > 0` declared is in `x > 0` and `-sqrt(a)` out.
    fn within(&self, ctx: &Context, value: &Ex) -> Option<bool> {
        if let Some(decided) = self.interval(ctx).and_then(|set| set.contains(value)) {
            return Some(decided);
        }
        // Per bound, by the sign of `value - c`; a declared bound that does not convert is
        // undecided, a missing one certainly holds.
        all_three(
            [(self.lower.as_ref(), true), (self.upper.as_ref(), false)]
                .into_iter()
                .map(|(bound, lower)| match bound {
                    Some(bound) => to_ex(ctx, &bound.value)
                        .ok()
                        .and_then(|c| sign_of_difference(value, &c, lower, bound.closed)),
                    None => Some(true),
                }),
        )
    }

    /// The range as the messages write it: `x > 0`, `x <= -2`, `0 < x < 3`,
    /// `-2 <= x <= 1/2` — one relation node printed; `None` when no bound is declared.
    fn range_text(&self) -> Option<String> {
        let end = |bound: &Option<Bound>| bound.as_ref().map(|b| (b.value.clone(), b.closed));
        range_relation(sym(&self.name), end(&self.lower), end(&self.upper))
            .map(|relation| print_canonical(&relation))
    }

    /// The words of this declaration's messages.
    fn words(&self) -> Words {
        match (self.integer, self.range_text()) {
            (true, Some(range)) => Words {
                preposition: "in",
                outside: format!("the integers with {range}"),
            },
            (true, None) => Words {
                preposition: "in",
                outside: "the integers".into(),
            },
            (false, Some(range)) => Words {
                preposition: "with",
                outside: range,
            },
            (false, None) => Words {
                preposition: "in",
                outside: "the real numbers".into(),
            },
        }
    }
}

/// Whether the name is complex for the request: the complex domain or the request's own
/// declaration of it. [`Declared::of`] answers `None` for this and for an undeclared name
/// alike, so a caller that must tell them apart asks here.
pub(crate) fn complex_for(settings: &EvalSettings, name: &str) -> bool {
    settings.domain == Domain::Complex
        || settings
            .assumptions
            .iter()
            .any(|a| a.var.as_str() == name && matches!(a.domain, VarDomain::Complex))
}

/// The words of the messages: the phrase after "outside" and "against", and the preposition
/// of the "No solutions" note — "with" for a bare range, "in" for a named domain.
struct Words {
    /// `with` for a bare range, `in` otherwise.
    preposition: &'static str,
    /// `x > 0`, `the real numbers`, `the integers with n > 0`, `the declared domains`.
    outside: String,
}

impl Words {
    /// The warning that not every solution could be checked against the declaration.
    fn could_not_check(&self) -> String {
        format!("could not check every solution against {}", self.outside)
    }
}

/// Whether `value` is an integer: symplex's own three-valued answer, and when it cannot
/// decide, a numeric read-out further than 1e-6 from the nearest integer counts as
/// `Some(false)`; anything else stays undecided.
fn integer_value(value: &Ex) -> Option<bool> {
    value.is_integer().or_else(|| match value.eval_f64() {
        Ok(v) if (v - v.round()).abs() > 1e-6 => Some(false),
        _ => None,
    })
}

/// A three-valued sign query on an expression.
type SignQuery = fn(&Ex) -> Option<bool>;

/// One bound by the sign of `value - c`: `Some(false)` when the bound is certainly broken,
/// `Some(true)` when it certainly holds, `None` otherwise. The upper bound reads the mirrored
/// queries — `value < c` is `value - c` negative — so one form serves both ends: an open end
/// reads the strict sign alone, a closed end the non-strict sign first, then the strict pair.
fn sign_of_difference(value: &Ex, c: &Ex, lower: bool, closed: bool) -> Option<bool> {
    let difference = (value - c).simplify();
    let (strict, nonstrict, opposite): (SignQuery, SignQuery, SignQuery) = if lower {
        (Ex::is_positive, Ex::is_nonnegative, Ex::is_negative)
    } else {
        (Ex::is_negative, Ex::is_nonpositive, Ex::is_positive)
    };
    if !closed {
        return strict(&difference);
    }
    nonstrict(&difference).or_else(|| match (strict(&difference), opposite(&difference)) {
        (Some(true), _) => Some(true),
        (_, Some(true)) => Some(false),
        _ => None,
    })
}

/// Whether a free symbol of `value` converts to a name satisfying `test`.
pub(crate) fn holds_symbol(value: &Ex, test: impl Fn(&str) -> bool) -> bool {
    value.free_symbols().iter().any(|symbol| {
        from_ex(symbol).is_ok_and(|expr| matches!(expr, Expr::Sym(name) if test(name.as_str())))
    })
}

/// Whether `value` holds an arbitrary constant (`@1`, …) — a parametric solution's free
/// unknown — so no declaration check could decide it.
fn holds_arbitrary_constant(value: &Ex) -> bool {
    holds_symbol(value, acas_expr::lexer::is_arbitrary_constant)
}

/// Whether `value` holds an integer parameter (`@n1`, …) — a solution family's parameter,
/// which no range or integer check could decide for every value it stands for. Unlike an
/// arbitrary constant, its realness is decidable (see [`Declared::allows`]).
fn holds_integer_parameter(value: &Ex) -> bool {
    holds_symbol(value, acas_expr::names::is_integer_parameter)
}

/// The outcome of checking the candidate solutions against the request's declarations.
pub(crate) struct Checked {
    /// Which candidates stay, in the candidates' order.
    keep: Vec<bool>,
    /// The note's parts when every candidate is left out: the count and the words.
    note: Option<(usize, Words)>,
    /// The warning texts: the count left out and the values the check could not decide.
    warnings: Vec<String>,
}

impl Checked {
    /// The candidates' answer: the note when every candidate is left out (`No principal
    /// solutions …; <periodic>` with a periodic text — the equation has more solutions),
    /// else `output` with the keep flags and the warnings joined, the periodic appended.
    pub(crate) fn answer(
        &self,
        periodic: Option<&str>,
        output: impl FnOnce(&[bool]) -> EngineResponse,
    ) -> EngineResponse {
        if let Some((left_out, words)) = &self.note {
            let note = match periodic {
                Some(text) => format!(
                    "No principal solutions {} {} ({left_out} left out); {text}",
                    words.preposition, words.outside
                ),
                None => format!(
                    "No solutions {} {} ({left_out} left out)",
                    words.preposition, words.outside
                ),
            };
            return Ok(EngineOutput {
                results: Vec::new(),
                note: Some(note),
                warning: None,
            });
        }
        let mut answer = output(&self.keep)?;
        let mut warnings = self.warnings.clone();
        warnings.extend(periodic.map(str::to_owned));
        answer.warning = joined_warnings(&warnings);
        Ok(answer)
    }
}

/// Checks each candidate — a list of (unknown, value) pairs — against the request's
/// declarations for those unknowns, and returns which stay plus the messages. A candidate
/// stays unless one of its values is certainly outside its unknown's declaration; a value
/// that holds an arbitrary constant or that the check cannot decide counts as undecided and
/// stays, with a warning. One declared unknown names its own declaration in the messages,
/// two or more read `the declared domains`; with nothing declared every candidate stays,
/// without a message.
pub(crate) fn check_solutions(
    ctx: &Context,
    settings: &EvalSettings,
    candidates: &[Vec<(&str, &Ex)>],
) -> Checked {
    // The distinct declared unknowns of the candidates, in order of first appearance.
    let mut declared: Vec<(&str, Declared)> = Vec::new();
    for candidate in candidates {
        for (name, _) in candidate {
            if !declared.iter().any(|(seen, _)| seen == name)
                && let Some(declaration) = Declared::of(settings, name)
            {
                declared.push((name, declaration));
            }
        }
    }
    let Some((_, first)) = declared.first() else {
        return Checked {
            keep: vec![true; candidates.len()],
            note: None,
            warnings: Vec::new(),
        };
    };
    // The messages name no single unknown when two or more are declared.
    let words = if declared.len() >= 2 {
        Words {
            preposition: "in",
            outside: "the declared domains".into(),
        }
    } else {
        first.words()
    };
    let mut keep = Vec::with_capacity(candidates.len());
    let mut undecided = false;
    for candidate in candidates {
        let mut stays = true;
        let mut candidate_undecided = false;
        for (name, value) in candidate {
            let Some((_, declaration)) = declared.iter().find(|(seen, _)| seen == name) else {
                continue;
            };
            if holds_arbitrary_constant(value) {
                candidate_undecided = true;
                continue;
            }
            match declaration.allows(ctx, value) {
                Some(false) => {
                    stays = false;
                    break;
                }
                Some(true) => {}
                None => candidate_undecided = true,
            }
        }
        keep.push(stays);
        undecided |= stays && candidate_undecided;
    }
    let left_out = keep.iter().filter(|stays| !**stays).count();
    let kept = left_out < keep.len();
    let mut warnings = Vec::new();
    if left_out > 0 && kept {
        warnings.push(format!(
            "{} solution{} outside {} left out",
            left_out,
            if left_out == 1 { "" } else { "s" },
            words.outside
        ));
    }
    if undecided {
        warnings.push(words.could_not_check());
    }
    let note = (left_out > 0 && !kept).then_some((left_out, words));
    Checked {
        keep,
        note,
        warnings,
    }
}

/// The values of one unknown answered through the request's declaration of it (see
/// [`check_solutions`]): the note when there is no value or none stays, else one result per survivor from
/// `output` with the warnings joined — what is left out, what could not be checked, and the
/// periodic text when one is given.
pub(crate) fn declared_answer(
    ctx: &Context,
    settings: &EvalSettings,
    unknown: &str,
    values: Vec<Ex>,
    periodic: Option<&str>,
    output: impl FnOnce(&str, &[Ex]) -> EngineResponse,
) -> EngineResponse {
    if values.is_empty() {
        return super::solve::no_solutions();
    }
    let candidates: Vec<Vec<(&str, &Ex)>> =
        values.iter().map(|value| vec![(unknown, value)]).collect();
    let checked = check_solutions(ctx, settings, &candidates);
    checked.answer(periodic, |keep| {
        let kept: Vec<Ex> = values
            .into_iter()
            .zip(keep)
            .filter_map(|(value, stays)| stays.then_some(value))
            .collect();
        output(unknown, &kept)
    })
}
