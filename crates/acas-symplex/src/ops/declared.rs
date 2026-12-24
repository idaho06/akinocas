//! The request's own declaration of an unknown, and the check that leaves the solutions
//! outside it out. Solve declares every unknown complex to find all roots; a root outside
//! what the request declares for the unknown — a range, real, integer — is left out and
//! counted in the message. The check is three-valued and never guesses: a value it cannot
//! decide stays, with a warning that says so. Values are checked in the context they were
//! computed in, so a parameter's own declaration decides a symbolic value.

use acas_engine::{EvalSettings, VarDomain};
use acas_expr::build::int;
use acas_expr::{Expr, print_canonical};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::expr::Ex;

use crate::context::{from_ex, to_ex};

/// What the request declares for one unknown: the real and integer requirements and the
/// optional lower and upper bound, each with an open or closed end. A `Real` entry, an
/// integer entry and any bound imply real; a `complex` entry lifts the filter altogether.
pub(crate) struct Declared {
    /// The unknown's name, for the range text of the messages.
    name: String,
    /// Whether the value must be real.
    real: bool,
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

impl Declared {
    /// The declaration of `name` in `settings`: `None` when the request declares nothing for
    /// it or declares it complex — no filter then. A later bound on the same side replaces
    /// an earlier one.
    pub(crate) fn of(settings: &EvalSettings, name: &str) -> Option<Declared> {
        let mut real = false;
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
                VarDomain::Real => real = true,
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
        // An integer entry and any bound imply real, as a `Real` entry does.
        let real = real || integer || lower.is_some() || upper.is_some();
        Some(Declared {
            name: name.to_owned(),
            real,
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

    /// Three-valued: `Some(false)` when one condition is certainly broken, `Some(true)` when
    /// all certainly hold, `None` when any cannot be decided — never a guess.
    pub(crate) fn allows(&self, ctx: &Context, value: &Ex) -> Option<bool> {
        let mut undecided = false;
        if self.real {
            match value.is_real() {
                Some(false) => return Some(false),
                Some(true) => {}
                None => undecided = true,
            }
        }
        if self.integer {
            match integer_value(value) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => undecided = true,
            }
        }
        if self.lower.is_some() || self.upper.is_some() {
            match self.within(ctx, value) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => undecided = true,
            }
        }
        (!undecided).then_some(true)
    }

    /// The bounds check: the interval of both ends first — it decides numeric values,
    /// radicals and `RootOf` roots — and when it cannot decide, each bound by the sign of
    /// the difference, so `sqrt(a)` with `a > 0` declared is in `x > 0` and `-sqrt(a)` out.
    fn within(&self, ctx: &Context, value: &Ex) -> Option<bool> {
        let lo = self
            .lower
            .as_ref()
            .and_then(|bound| to_ex(ctx, &bound.value).ok());
        let hi = self
            .upper
            .as_ref()
            .and_then(|bound| to_ex(ctx, &bound.value).ok());
        // The interval decides both ends at once when every declared bound converts; a
        // missing end is the matching infinity.
        if self.lower.is_some() == lo.is_some() && self.upper.is_some() == hi.is_some() {
            let kind = IntervalKind::from_open_ends(
                self.lower.as_ref().is_some_and(|bound| !bound.closed),
                self.upper.as_ref().is_some_and(|bound| !bound.closed),
            );
            let lo_ex = lo.clone().unwrap_or_else(|| ctx.neg_infinity());
            let hi_ex = hi.clone().unwrap_or_else(|| ctx.infinity());
            let decided = ctx.interval(&lo_ex, &hi_ex, kind).contains(value);
            if decided.is_some() {
                return decided;
            }
        }
        // Per bound, by the sign of `value - c`; a declared bound that does not convert is
        // undecided.
        let mut undecided = false;
        for (bound, c, lower) in [
            (self.lower.as_ref(), lo.as_ref(), true),
            (self.upper.as_ref(), hi.as_ref(), false),
        ] {
            let Some(bound) = bound else {
                continue;
            };
            let Some(c) = c else {
                undecided = true;
                continue;
            };
            match sign_of_difference(value, c, lower, bound.closed) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => undecided = true,
            }
        }
        (!undecided).then_some(true)
    }

    /// The range as the messages write it: `x > 0`, `x <= -2`, `0 < x < 3`,
    /// `-2 <= x <= 1/2` — the bounds as canonical text; `None` when no bound is declared.
    fn range_text(&self) -> Option<String> {
        match (&self.lower, &self.upper) {
            (Some(lower), Some(upper)) => Some(format!(
                "{} {} {} {} {}",
                print_canonical(&lower.value),
                if lower.closed { "<=" } else { "<" },
                self.name,
                if upper.closed { "<=" } else { "<" },
                print_canonical(&upper.value)
            )),
            (Some(lower), None) => Some(format!(
                "{} {} {}",
                self.name,
                if lower.closed { ">=" } else { ">" },
                print_canonical(&lower.value)
            )),
            (None, Some(upper)) => Some(format!(
                "{} {} {}",
                self.name,
                if upper.closed { "<=" } else { "<" },
                print_canonical(&upper.value)
            )),
            (None, None) => None,
        }
    }

    /// The words of this declaration's messages.
    fn words(&self) -> Words {
        match (self.integer, self.range_text()) {
            (true, Some(range)) => Words {
                outside: format!("the integers with {range}"),
                no_solutions: format!("in the integers with {range}"),
            },
            (true, None) => Words {
                outside: "the integers".into(),
                no_solutions: "in the integers".into(),
            },
            (false, Some(range)) => Words {
                outside: range.clone(),
                no_solutions: format!("with {range}"),
            },
            (false, None) => Words {
                outside: "the real numbers".into(),
                no_solutions: "in the real numbers".into(),
            },
        }
    }
}

/// The words of the messages: the phrase after "outside" and "against", and the phrase
/// after "No solutions" — a range takes "with", a named domain "in".
struct Words {
    /// `x > 0`, `the real numbers`, `the integers with n > 0`, `the declared domains`.
    outside: String,
    /// `with x > 0`, `in the real numbers`, `in the integers with n > 0`,
    /// `in the declared domains`.
    no_solutions: String,
}

/// The words when two or more unknowns are declared: the messages name no single one.
fn declared_domains_words() -> Words {
    Words {
        outside: "the declared domains".into(),
        no_solutions: "in the declared domains".into(),
    }
}

/// Whether `value` is an integer: symplex's own three-valued answer, and when it cannot
/// decide, a numeric read-out further than 1e-6 from the nearest integer counts as
/// `Some(false)`; anything else stays undecided.
fn integer_value(value: &Ex) -> Option<bool> {
    match value.is_integer() {
        Some(decided) => Some(decided),
        None => match value.eval_f64() {
            Ok(v) if (v - v.round()).abs() > 1e-6 => Some(false),
            _ => None,
        },
    }
}

/// One bound by the sign of `value - c`: `Some(false)` when the bound is certainly broken,
/// `Some(true)` when it certainly holds, `None` otherwise. Open ends read the strict sign,
/// closed ends the non-strict one with the strict pair as the fallback.
fn sign_of_difference(value: &Ex, c: &Ex, lower: bool, closed: bool) -> Option<bool> {
    let difference = (value - c).simplify();
    match (lower, closed) {
        (true, false) => difference.is_positive(),
        (false, false) => difference.is_negative(),
        (true, true) => at_least_zero(&difference),
        (false, true) => at_most_zero(&difference),
    }
}

/// Whether `difference >= 0`: the non-strict sign first, then the strict pair — positive
/// holds, negative breaks; anything else is undecided.
fn at_least_zero(difference: &Ex) -> Option<bool> {
    match difference.is_nonnegative() {
        Some(decided) => Some(decided),
        None => match (difference.is_positive(), difference.is_negative()) {
            (Some(true), _) => Some(true),
            (_, Some(true)) => Some(false),
            _ => None,
        },
    }
}

/// Whether `difference <= 0`, mirrored (see [`at_least_zero`]).
fn at_most_zero(difference: &Ex) -> Option<bool> {
    match difference.is_nonpositive() {
        Some(decided) => Some(decided),
        None => match (difference.is_negative(), difference.is_positive()) {
            (Some(true), _) => Some(true),
            (_, Some(true)) => Some(false),
            _ => None,
        },
    }
}

/// Whether `value` holds an arbitrary constant (`@1`, …) — a parametric solution's free
/// unknown — so no declaration check could decide it.
fn holds_arbitrary_constant(value: &Ex) -> bool {
    value.free_symbols().iter().any(|symbol| {
        from_ex(symbol).is_ok_and(|expr| {
            matches!(expr, Expr::Sym(name)
                if acas_expr::lexer::is_arbitrary_constant(name.as_str()))
        })
    })
}

/// The outcome of checking the candidate solutions against the request's declarations.
pub(crate) struct Checked {
    /// Which candidates stay, in the candidates' order.
    pub(crate) keep: Vec<bool>,
    /// The note when every candidate is left out: `No solutions … (n left out)`.
    pub(crate) note: Option<String>,
    /// The warning texts: the count left out and the values the check could not decide.
    pub(crate) warnings: Vec<String>,
}

/// Checks each candidate — a list of (unknown, value) pairs — against the request's
/// declarations for those unknowns, and returns which stay plus the messages; `None` when no
/// unknown of the candidates is declared, so nothing filters. A candidate stays unless one
/// of its values is certainly outside its unknown's declaration; a value that holds an
/// arbitrary constant or that the check cannot decide counts as undecided and stays, with a
/// warning. One declared unknown names its own declaration in the messages, two or more
/// read `the declared domains`.
pub(crate) fn check_solutions(
    ctx: &Context,
    settings: &EvalSettings,
    candidates: &[Vec<(&str, &Ex)>],
) -> Option<Checked> {
    if candidates.is_empty() {
        return None;
    }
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
    if declared.is_empty() {
        return None;
    }
    let words = if declared.len() >= 2 {
        declared_domains_words()
    } else {
        declared[0].1.words()
    };
    let mut keep = Vec::with_capacity(candidates.len());
    let mut left_out = 0usize;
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
        if stays {
            undecided |= candidate_undecided;
        } else {
            left_out += 1;
        }
    }
    let kept = keep.iter().any(|stays| *stays);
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
        warnings.push(format!(
            "could not check every solution against {}",
            words.outside
        ));
    }
    let note = (left_out > 0 && !kept).then(|| {
        format!(
            "No solutions {} ({} left out)",
            words.no_solutions, left_out
        )
    });
    Some(Checked {
        keep,
        note,
        warnings,
    })
}
