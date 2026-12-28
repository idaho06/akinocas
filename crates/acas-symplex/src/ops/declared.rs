//! The request's own declaration of an unknown, and the check that leaves the solutions
//! outside it out. Solve declares every unknown complex to find all roots; a root outside
//! what the request declares for the unknown — a range, real, integer — is left out and
//! counted in the message, and so is a root where the typed equation is not real, when the
//! unknown is declared real or narrower, or undefined, for every unknown (see
//! [`super::conditions`]). The check is three-valued and never guesses: a value it cannot
//! decide stays, with a warning that says so. Values are checked in the context they were
//! computed in, so a parameter's own declaration decides a symbolic value.

use std::collections::{BTreeMap, BTreeSet};

use acas_engine::{Domain, EngineOutput, EngineResponse, EvalSettings, VarDomain};
use acas_expr::build::{int, node, sym};
use acas_expr::{ChainKind, Expr, Head, print_canonical};
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::expr::{Ex, ExprType, SetEx};

use crate::context::{free_names, from_ex, to_ex};
use crate::present::present;

use super::conditions::{self, Condition, Kind};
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

/// The warning that not every solution could be checked against `outside` — a declaration's
/// words or the equation's domain.
pub(crate) fn could_not_check_against(outside: &str) -> String {
    format!("could not check every solution against {outside}")
}

/// The warning that not every solution could be checked against the domain of the equation.
pub(crate) fn could_not_check_domain() -> String {
    could_not_check_against("the domain of the equation")
}

impl Words {
    /// The warning that not every solution could be checked against the declaration.
    fn could_not_check(&self) -> String {
        could_not_check_against(&self.outside)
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

/// The outcome of checking the candidate solutions against the request's declarations and the
/// equation's conditions.
pub(crate) struct Checked {
    /// Which candidates stay, in the candidates' order.
    keep: Vec<bool>,
    /// What was left out, when any check applies: the counts by the declaration and by the
    /// conditions, with the declaration's words for the messages.
    left_out: Option<LeftOut>,
    /// The warning texts: the counts left out and the values the checks could not decide.
    warnings: Vec<String>,
}

/// The counts of the candidates each check left out, with the declaration's words for the
/// messages. The checks run in order — the declaration, then the definedness conditions,
/// then the realness conditions — each only on the candidates the earlier ones keep, so a
/// candidate left out is counted by one check only.
struct LeftOut {
    /// Left out by the declaration.
    declared: usize,
    /// Left out where the equation is undefined.
    undefined: usize,
    /// Left out where the equation is not real.
    conditions: usize,
    /// The declaration's words for the messages; `None` when nothing is declared.
    words: Option<Words>,
}

impl LeftOut {
    /// The declaration's words for the messages; a positive `declared` count implies them.
    fn declared_words(&self) -> &Words {
        self.words.as_ref().expect("declared words")
    }
}

/// The plural ending of a count of solutions: `""` for one, `"s"` otherwise.
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// The phrase of the condition classes' messages — "left out where the equation is" followed
/// by the reason, `undefined` or `not real`.
fn left_out_where(reason: &str) -> String {
    format!("left out where the equation is {reason}")
}

/// The warning text of `count` solutions left out where the equation is `reason`.
fn left_out_text(count: usize, reason: &str) -> String {
    format!(
        "{count} solution{} {}",
        plural(count),
        left_out_where(reason)
    )
}

impl Checked {
    /// The candidates' answer: the note when no candidate stays and something was left out,
    /// else `output` with the keep flags and the warnings joined, the periodic appended.
    pub(crate) fn answer(
        self,
        periodic: Option<&str>,
        output: impl FnOnce(&[bool]) -> EngineResponse,
    ) -> EngineResponse {
        if let Some(note) = self.note(periodic) {
            return Ok(EngineOutput {
                results: Vec::new(),
                note: Some(note),
                warning: None,
            });
        }
        let mut answer = output(&self.keep)?;
        let mut warnings = self.warnings;
        warnings.extend(periodic.map(str::to_owned));
        answer.warning = joined_warnings(&warnings);
        Ok(answer)
    }

    /// The note when no candidate stays and at least one was left out: the declaration's own
    /// note where it left candidates out, then each condition class's count in check order —
    /// "No solutions found" with the count where no earlier check left any out — and the
    /// periodic text last.
    fn note(&self, periodic: Option<&str>) -> Option<String> {
        let left_out = self.left_out.as_ref()?;
        if self.keep.iter().any(|stays| *stays) {
            return None;
        }
        let mut parts = Vec::new();
        if left_out.declared > 0 {
            let words = left_out.declared_words();
            let head = if periodic.is_some() {
                "No principal solutions"
            } else {
                "No solutions"
            };
            parts.push(format!(
                "{head} {} {} ({} left out)",
                words.preposition, words.outside, left_out.declared
            ));
        }
        // A class opens the note with its count when no earlier part did.
        for (count, reason) in [
            (left_out.undefined, "undefined"),
            (left_out.conditions, "not real"),
        ] {
            if count == 0 {
                continue;
            }
            parts.push(if parts.is_empty() {
                format!("No solutions found ({count} {})", left_out_where(reason))
            } else {
                left_out_text(count, reason)
            });
        }
        parts.extend(periodic.map(str::to_owned));
        Some(parts.join("; "))
    }
}

/// Checks each candidate — a list of (unknown, value) pairs — against the request's
/// declarations for those unknowns and the equation's conditions, and returns which stay
/// plus the messages. A candidate stays unless one of its values is certainly outside its
/// unknown's declaration or certainly breaks a condition; a value that holds an arbitrary
/// constant or that a check cannot decide counts as undecided and stays, with a warning. The
/// checks run in order — the declaration, then the definedness conditions, then the realness
/// conditions — each only on the candidates the earlier ones keep, so a candidate left out is
/// counted by one check only. The realness conditions apply only where their argument holds a
/// declared unknown; the definedness conditions apply where their argument holds any unknown,
/// declared or not — one on parameters alone says nothing about the solutions. A defined
/// condition that a staying candidate's arbitrary constants leave undecided and that can
/// vanish (see [`can_vanish`]) adds the warning naming where the answer holds. One declared
/// unknown names its own declaration in the messages, two or more read `the declared domains`.
pub(crate) fn check_solutions(
    ctx: &Context,
    settings: &EvalSettings,
    candidates: &[Vec<(&str, &Ex)>],
    expr: &Expr,
) -> Checked {
    // The distinct unknowns of the candidates: what a condition's value still holds counts as
    // a parameter only when it is not one of these.
    let unknowns: BTreeSet<&str> = candidates
        .iter()
        .flat_map(|candidate| candidate.iter().map(|(name, _)| *name))
        .collect();
    // The request's declaration of each unknown that has one.
    let declared: BTreeMap<&str, Declared> = unknowns
        .iter()
        .filter_map(|&name| Declared::of(settings, name).map(|declaration| (name, declaration)))
        .collect();
    // The messages name no single unknown when two or more are declared.
    let words = if declared.len() >= 2 {
        Some(Words {
            preposition: "in",
            outside: "the declared domains".into(),
        })
    } else {
        declared.first_key_value().map(|(_, first)| first.words())
    };
    let collected = conditions::of(expr);
    // The definedness conditions that apply — their argument holds an unknown, declared or
    // not.
    let defined = applicable_conditions(ctx, &collected.defined, |name| unknowns.contains(name));
    if declared.is_empty() && defined.is_empty() {
        // Nothing declared and no definedness condition applies: every candidate stays.
        return Checked {
            keep: vec![true; candidates.len()],
            left_out: None,
            warnings: Vec::new(),
        };
    }
    // The realness conditions that apply — their argument holds a declared unknown; none can
    // when nothing is declared.
    let applicable = if declared.is_empty() {
        Vec::new()
    } else {
        applicable_conditions(ctx, &collected.real, |name| declared.contains_key(name))
    };
    let mut keep = Vec::with_capacity(candidates.len());
    let mut undecided = false;
    let mut domain_undecided = false;
    // The substituted arguments of the defined conditions a staying candidate leaves
    // undecided on its arbitrary constants and that can vanish — what the answer holds only
    // where they are nonzero.
    let mut held_conditions: Vec<Ex> = Vec::new();
    let mut left_out = LeftOut {
        declared: 0,
        undefined: 0,
        conditions: 0,
        words,
    };
    for candidate in candidates {
        let mut candidate_undecided = false;
        let mut candidate_domain_undecided = false;
        let mut stays = true;
        for (name, value) in candidate {
            let Some(declaration) = declared.get(*name) else {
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
        if stays {
            // The conditions are checked on the candidates the declaration keeps, against the
            // candidate's values substituted once for all the conditions. The classes run in
            // check order, each only while the candidate stays, so a candidate left out is
            // counted by one class only.
            let constants: Vec<(Ex, Ex)> = candidate
                .iter()
                .map(|(name, value)| (ctx.symbol(name), (*value).clone()))
                .collect();
            let mut held: Vec<Ex> = Vec::new();
            for (class, count, defined_class) in [
                (&defined, &mut left_out.undefined, true),
                (&applicable, &mut left_out.conditions, false),
            ] {
                if !stays {
                    break;
                }
                for (argument, kind) in class {
                    match condition_verdict(argument, *kind, &constants, &unknowns) {
                        Verdict::Broken => {
                            stays = false;
                            break;
                        }
                        Verdict::Holds => {}
                        Verdict::UndecidedConstant(value) => {
                            candidate_undecided = true;
                            // A defined condition the arbitrary constants leave undecided and
                            // that can vanish names where the answer holds.
                            if defined_class
                                && can_vanish(&value, settings)
                                && !held.contains(&value)
                            {
                                held.push(value);
                            }
                        }
                        Verdict::UndecidedDomain => candidate_domain_undecided = true,
                    }
                }
                if !stays {
                    *count += 1;
                }
            }
            if stays {
                held_conditions.extend(held);
            }
        } else {
            left_out.declared += 1;
        }
        keep.push(stays);
        undecided |= stays && candidate_undecided;
        domain_undecided |= stays && candidate_domain_undecided;
    }
    let kept = keep.iter().any(|stays| *stays);
    let mut warnings = Vec::new();
    if left_out.declared > 0 && kept {
        let outside = &left_out.declared_words().outside;
        warnings.push(format!(
            "{} solution{} outside {} left out",
            left_out.declared,
            plural(left_out.declared),
            outside
        ));
    }
    if kept {
        for (count, reason) in [
            (left_out.undefined, "undefined"),
            (left_out.conditions, "not real"),
        ] {
            if count > 0 {
                warnings.push(left_out_text(count, reason));
            }
        }
    }
    if undecided && let Some(words) = &left_out.words {
        warnings.push(words.could_not_check());
    }
    if domain_undecided {
        warnings.push(could_not_check_domain());
    }
    if !held_conditions.is_empty() {
        let printed = held_conditions
            .iter()
            .filter_map(|value| {
                from_ex(value)
                    .ok()
                    .map(|expr| format!("{} /= 0", print_canonical(&present(expr))))
            })
            .collect::<Vec<_>>()
            .join(", ");
        if !printed.is_empty() {
            warnings.push(format!("holds only where {printed}"));
        }
    }
    Checked {
        keep,
        left_out: Some(left_out),
        warnings,
    }
}

/// The conditions of `collected` that apply — their argument holds a name satisfying
/// `applies` — converted once in `ctx`. One whose argument does not convert cannot be
/// checked and is skipped.
fn applicable_conditions(
    ctx: &Context,
    collected: &[Condition],
    applies: impl Fn(&str) -> bool,
) -> Vec<(Ex, Kind)> {
    collected
        .iter()
        .filter(|condition| {
            free_names(&condition.argument)
                .iter()
                .any(|name| applies(name))
        })
        .filter_map(|condition| {
            to_ex(ctx, &condition.argument)
                .ok()
                .map(|argument| (argument, condition.kind))
        })
        .collect()
}

/// The verdict of one condition at one candidate.
enum Verdict {
    /// The candidate stays silently: the condition certainly holds, or is undecided on a value
    /// still holding a parameter.
    Holds,
    /// The condition is certainly broken: the candidate is left out.
    Broken,
    /// Undecided, the value holding an arbitrary constant: the declaration's own handling. The
    /// value rides along, for the defined class's warning of where the answer holds.
    UndecidedConstant(Ex),
    /// Undecided otherwise — an integer parameter `@n1` above all: the candidate stays with
    /// the domain warning.
    UndecidedDomain,
}

impl Kind {
    /// Whether `value` certainly has the sign the kind requires of a condition's argument.
    fn holds(self, value: &Ex) -> Option<bool> {
        match self {
            Kind::NonNegative => value.is_nonnegative(),
            Kind::Positive => value.is_positive(),
            Kind::NonZero => obviously_nonzero(value).then_some(true),
        }
    }

    /// Whether `value` certainly breaks the sign the kind requires.
    fn broken(self, value: &Ex) -> Option<bool> {
        match self {
            Kind::NonNegative => value.is_negative(),
            Kind::Positive => value.is_nonpositive(),
            Kind::NonZero => value.is_zero(),
        }
    }
}

/// Whether `value` is certainly nonzero: symplex's own zero query when it decides, and where
/// it cannot, structurally — a product or negation of certainly nonzero values, a power of a
/// certainly nonzero base, and a negative integer power at all — `1/b` is never zero, at
/// `b = 0` it is `zoo`. This keeps a family like `x = 1/(2*pi*@n1)` or `x = pi*@n1 + pi/4`
/// (whose `cos` simplifies to `(-1)^@n1*sqrt(2)/2`) from warning about a pole it never meets,
/// while `pi*@n1` at `@n1 = 0` still warns.
fn obviously_nonzero(value: &Ex) -> bool {
    if value.is_zero() == Some(false) {
        return true;
    }
    match value.expr_type() {
        ExprType::Mul | ExprType::Neg => value.args().iter().all(obviously_nonzero),
        ExprType::Pow => {
            let args = value.args();
            let [base, exponent] = args.as_slice() else {
                return false;
            };
            // A negative integer exponent gives `1/base^|e|`, never zero.
            if exponent.is_integer() == Some(true) && exponent.is_negative() == Some(true) {
                return true;
            }
            obviously_nonzero(base)
        }
        _ => false,
    }
}

/// The three-valued verdict of one condition at one candidate: the candidate's values
/// substituted into the condition's argument (once per candidate, see [`check_solutions`]),
/// simplified, and queried by the kind's sign. A violation counts only when proved — a
/// floating-point value near zero is not proof, a zero radicand of an even root is allowed,
/// and a nested quotient at a zero denominator reads as `nan` or `zoo` rather than zero, so
/// the inner denominator's own condition catches it. An undecided value is classified by what
/// it still holds, read in one pass over its free symbols: an arbitrary constant keeps the
/// declaration's own handling, an integer parameter `@n1` — which may violate the condition
/// only for some members of a family — keeps the candidate with the domain warning, any other
/// parameter (a free name that is not an unknown) keeps it silently, and anything else keeps
/// it with the domain warning.
fn condition_verdict(
    argument: &Ex,
    kind: Kind,
    constants: &[(Ex, Ex)],
    unknowns: &BTreeSet<&str>,
) -> Verdict {
    let value = super::solve::substitute_constants(argument, constants).simplify();
    if kind.broken(&value) == Some(true) {
        return Verdict::Broken;
    }
    if kind.holds(&value) == Some(true) {
        return Verdict::Holds;
    }
    // What the undecided value still holds, in one pass over its free symbols.
    let mut constant = false;
    let mut integer_parameter = false;
    let mut parameter = false;
    for symbol in value.free_symbols() {
        let Ok(Expr::Sym(name)) = from_ex(&symbol) else {
            continue;
        };
        constant |= acas_expr::lexer::is_arbitrary_constant(name.as_str());
        integer_parameter |= acas_expr::names::is_integer_parameter(name.as_str());
        parameter |= !unknowns.contains(name.as_str());
    }
    if constant {
        return Verdict::UndecidedConstant(value);
    }
    if integer_parameter {
        return Verdict::UndecidedDomain;
    }
    if parameter {
        return Verdict::Holds;
    }
    Verdict::UndecidedDomain
}

/// Whether the substituted condition argument `value` can vanish for some value of the
/// arbitrary constants it holds: not proven nonzero for every value. The proof is a zero set
/// decided empty — in one of the constants, over the reals in the real domain — so an
/// argument that cannot be decided counts as able to vanish.
fn can_vanish(value: &Ex, settings: &EvalSettings) -> bool {
    let ctx = value.context();
    let proven = value.free_symbols().iter().any(|symbol| {
        let Ok(Expr::Sym(name)) = from_ex(symbol) else {
            return false;
        };
        if !acas_expr::lexer::is_arbitrary_constant(name.as_str()) {
            return false;
        }
        let zeros = value.solve_as_set(symbol).simplify();
        let over = if settings.domain == Domain::Real {
            ctx.reals().intersection(&zeros).simplify()
        } else {
            zeros
        };
        over.is_empty() == Some(true)
    });
    !proven
}

/// The values of one unknown answered through the request's declaration of it and the
/// equation's conditions (see [`check_solutions`]): the note when there is no value or none
/// stays, else one result per survivor from `output` with the warnings joined — what is left
/// out, what could not be checked, and the periodic text when one is given.
pub(crate) fn declared_answer(
    ctx: &Context,
    settings: &EvalSettings,
    unknown: &str,
    values: Vec<Ex>,
    periodic: Option<&str>,
    expr: &Expr,
    output: impl FnOnce(&str, &[Ex]) -> EngineResponse,
) -> EngineResponse {
    if values.is_empty() {
        return super::solve::no_solutions();
    }
    let candidates: Vec<Vec<(&str, &Ex)>> =
        values.iter().map(|value| vec![(unknown, value)]).collect();
    let checked = check_solutions(ctx, settings, &candidates, expr);
    checked.answer(periodic, |keep| {
        let kept: Vec<Ex> = values
            .into_iter()
            .zip(keep)
            .filter_map(|(value, stays)| stays.then_some(value))
            .collect();
        output(unknown, &kept)
    })
}
