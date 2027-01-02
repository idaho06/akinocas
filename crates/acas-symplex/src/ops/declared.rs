//! The request's own declaration of an unknown, and the check that leaves the solutions
//! outside it out. Solve declares every unknown complex to find all roots; a root outside
//! what the request declares for the unknown — a range, real, integer — is left out and
//! counted in the message, and so is a root where the typed equation is not real, when the
//! unknown is declared real or narrower, or undefined, for every unknown (see
//! [`super::conditions`]). The check is three-valued and never guesses: a value it cannot
//! decide stays, with a warning that says so. Values are checked in the context they were
//! computed in, so a parameter's own declaration decides a symbolic value.

use acas_i18n::Text;
use std::collections::{BTreeMap, BTreeSet};

use acas_engine::{Domain, EngineOutput, EngineResponse, EvalSettings, VarDomain};
use acas_expr::build::{int, node, sym};
use acas_expr::{ChainKind, Expr, Head, exact_number, print_canonical};
use num_bigint::Sign;
use symplex::base::interval::IntervalKind;
use symplex::context::Context;
use symplex::expr::{Ex, SetEx};

use crate::context::{from_ex, to_ex};

use super::conditions::{self, Condition, Kind, Verdict, applicable_conditions, condition_verdict};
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

    /// Whether the declaration makes the unknown a positive integer: an integer entry and a
    /// lower bound that proves the value above zero — a bound above 0, or 0 with an open end
    /// (`n integer` with `n > 0`, or an equivalent range). A symbolic matrix power's formula
    /// holds only for n >= 1, so this is the declaration that power asks for; a bound that
    /// is not an exact number proves nothing.
    pub(crate) fn positive_integer(&self) -> bool {
        if !self.integer {
            return false;
        }
        let Some(bound) = &self.lower else {
            return false;
        };
        match exact_number(&bound.value).map(|value| value.numer().sign()) {
            Some(Sign::Plus) => true,
            Some(Sign::NoSign) => !bound.closed,
            _ => false,
        }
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
    pub(crate) fn could_not_check_warning(&self) -> Option<Text> {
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
                preposition: Preposition::In,
                outside: text!(
                    "msg-engine-integers-with",
                    "the integers with {range}",
                    range
                ),
            },
            (true, None) => Words {
                preposition: Preposition::In,
                outside: text!("msg-engine-integers", "the integers"),
            },
            (false, Some(range)) => Words {
                preposition: Preposition::With,
                outside: Text::plain(range),
            },
            (false, None) => Words {
                preposition: Preposition::In,
                outside: text!("msg-engine-reals", "the real numbers"),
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

/// Whether the request declares `name` a positive integer (see [`Declared::positive_integer`]);
/// `false` for an undeclared name and one declared complex alike, so a caller that only asks
/// for the positive integer does not tell them apart.
pub(crate) fn positive_integer_for(settings: &EvalSettings, name: &str) -> bool {
    Declared::of(settings, name).is_some_and(|declared| declared.positive_integer())
}

/// The preposition of the "No solutions" note.
#[derive(Clone, Copy)]
enum Preposition {
    /// Before a bare range.
    With,
    /// Before a named domain.
    In,
}

/// Why the equation rules a solution out.
#[derive(Clone, Copy)]
enum Reason {
    Undefined,
    NotReal,
}

impl Reason {
    /// The English words of the reason.
    fn word(self) -> &'static str {
        match self {
            Reason::Undefined => "undefined",
            Reason::NotReal => "not real",
        }
    }
}

/// The words of the messages: the phrase after "outside" and "against", and the preposition
/// of the "No solutions" note.
struct Words {
    /// [`Preposition::With`] for a bare range.
    preposition: Preposition,
    /// `x > 0`, `the real numbers`, `the integers with n > 0`, `the declared domains`.
    outside: Text,
}

/// The warning that not every solution could be checked against `outside` — a declaration's
/// words or the equation's domain.
pub(crate) fn could_not_check_against(outside: Text) -> Text {
    let english = format!("could not check every solution against {outside}");
    Text::new("msg-engine-unchecked", english).arg("outside", outside)
}

/// The warning that not every solution could be checked against the domain of the equation.
pub(crate) fn could_not_check_domain() -> Text {
    could_not_check_against(text!(
        "msg-engine-equation-domain",
        "the domain of the equation"
    ))
}

impl Words {
    /// The warning that not every solution could be checked against the declaration.
    fn could_not_check(&self) -> Text {
        could_not_check_against(self.outside.clone())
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
pub(crate) fn holds_arbitrary_constant(value: &Ex) -> bool {
    holds_symbol(value, acas_expr::lexer::is_arbitrary_constant)
}

/// Whether `value` holds an integer parameter (`@n1`, …) — a solution family's parameter,
/// which no range or integer check could decide for every value it stands for. Unlike an
/// arbitrary constant, its realness is decidable (see [`Declared::allows`]).
pub(crate) fn holds_integer_parameter(value: &Ex) -> bool {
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
    warnings: Vec<Text>,
    /// The values that must not vanish for the answer to hold, on arbitrary constants and
    /// parameters.
    held: Vec<Ex>,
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
    not_real: usize,
    /// The declaration's words for the messages; `None` when nothing is declared.
    words: Option<Words>,
}

impl LeftOut {
    /// The declaration's words for the messages; a positive `declared` count implies them.
    fn declared_words(&self) -> &Words {
        self.words.as_ref().expect("declared words")
    }

    /// The counts of the condition classes with their reasons, in check order.
    fn by_class(&self) -> [(usize, Reason); 2] {
        [
            (self.undefined, Reason::Undefined),
            (self.not_real, Reason::NotReal),
        ]
    }
}

/// The plural ending of a count of solutions: `""` for one, `"s"` otherwise.
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// `count` solutions left out where the equation is `reason`.
fn left_out_text(count: usize, reason: Reason) -> Text {
    let id = match reason {
        Reason::Undefined => "msg-engine-left-out-undefined",
        Reason::NotReal => "msg-engine-left-out-not-real",
    };
    let english = format!(
        "{count} solution{} left out where the equation is {}",
        plural(count),
        reason.word()
    );
    Text::new(id, english).count(count)
}

/// `count` solutions left out for being outside what is declared.
fn outside_left_out(count: usize, outside: &Text) -> Text {
    let english = format!(
        "{count} solution{} outside {outside} left out",
        plural(count)
    );
    Text::new("msg-engine-left-out-outside", english)
        .arg("outside", outside.clone())
        .count(count)
}

/// The note of a declaration that leaves out every solution; `principal` when only the
/// principal solutions were looked at.
fn none_declared(words: &Words, principal: bool, count: usize) -> Text {
    let (preposition, plain_id, principal_id) = match words.preposition {
        Preposition::With => (
            "with",
            "msg-engine-none-with",
            "msg-engine-none-principal-with",
        ),
        Preposition::In => ("in", "msg-engine-none-in", "msg-engine-none-principal-in"),
    };
    let (head, id) = if principal {
        ("No principal solutions", principal_id)
    } else {
        ("No solutions", plain_id)
    };
    let outside = &words.outside;
    let english = format!("{head} {preposition} {outside} ({count} left out)");
    Text::new(id, english)
        .arg("outside", outside.clone())
        .count(count)
}

/// The note that every solution was left out where the equation is `reason`.
fn none_found(count: usize, reason: Reason) -> Text {
    let id = match reason {
        Reason::Undefined => "msg-engine-none-undefined",
        Reason::NotReal => "msg-engine-none-not-real",
    };
    let english = format!(
        "No solutions found ({count} left out where the equation is {})",
        reason.word()
    );
    Text::new(id, english).count(count)
}

impl Checked {
    /// The candidates' answer: the note when no candidate stays and something was left out,
    /// else `output` with the keep flags and the warnings joined, the periodic appended. Where
    /// the answer holds is added to `holds_where`.
    pub(crate) fn answer(
        self,
        periodic: Option<&Text>,
        settings: &EvalSettings,
        holds_where: &mut Vec<Expr>,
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
        holds_where.extend(conditions::holds_only_where(
            self.held,
            &answer.results,
            settings,
        ));
        let mut warnings = self.warnings;
        warnings.extend(periodic.cloned());
        answer.warning = joined_warnings(&warnings);
        Ok(answer)
    }

    /// The note when no candidate stays and at least one was left out: the declaration's own
    /// note where it left candidates out, then each condition class's count in check order —
    /// "No solutions found" with the count where no earlier check left any out — and the
    /// periodic text last.
    fn note(&self, periodic: Option<&Text>) -> Option<Text> {
        let left_out = self.left_out.as_ref()?;
        if self.keep.iter().any(|stays| *stays) {
            return None;
        }
        let mut parts = Vec::new();
        if left_out.declared > 0 {
            parts.push(none_declared(
                left_out.declared_words(),
                periodic.is_some(),
                left_out.declared,
            ));
        }
        // A class opens the note with its count when no earlier part did.
        for (count, reason) in left_out.by_class() {
            if count == 0 {
                continue;
            }
            parts.push(if parts.is_empty() {
                none_found(count, reason)
            } else {
                left_out_text(count, reason)
            });
        }
        parts.extend(periodic.cloned());
        Text::join(parts, "; ")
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
/// declared or not. A definedness condition on parameters alone, and one a staying candidate
/// leaves undecided on its arbitrary constants or the parameters, name where the answer holds
/// (see [`conditions::holds_only_where`]). One declared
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
            preposition: Preposition::In,
            outside: text!("msg-engine-declared-domains", "the declared domains"),
        })
    } else {
        declared.first_key_value().map(|(_, first)| first.words())
    };
    let collected = conditions::of(expr);
    let (defined, real): (Vec<&Condition>, Vec<&Condition>) = collected
        .iter()
        .partition(|condition| condition.kind == Kind::NonZero);
    // The definedness conditions that apply — their argument holds an unknown, declared or
    // not.
    let defined = applicable_conditions(ctx, &defined, |name| unknowns.contains(name));
    // The definedness conditions on parameters alone hold for every candidate or for none.
    let mut held_conditions = conditions::on_parameters(ctx, &collected, &unknowns);
    if declared.is_empty() && defined.is_empty() {
        // Nothing declared and no definedness condition on an unknown: every candidate stays.
        return Checked {
            keep: vec![true; candidates.len()],
            left_out: None,
            warnings: Vec::new(),
            held: held_conditions,
        };
    }
    // The realness conditions that apply — their argument holds a declared unknown; none can
    // when nothing is declared.
    let real = if declared.is_empty() {
        Vec::new()
    } else {
        applicable_conditions(ctx, &real, |name| declared.contains_key(name))
    };
    let mut keep = Vec::with_capacity(candidates.len());
    let mut undecided = false;
    let mut domain_undecided = false;
    let mut left_out = LeftOut {
        declared: 0,
        undefined: 0,
        not_real: 0,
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
            let substitutions: Vec<(Ex, Ex)> = candidate
                .iter()
                .map(|(name, value)| (ctx.symbol(name), (*value).clone()))
                .collect();
            let mut held: Vec<Ex> = Vec::new();
            for (class, count, defined_class) in [
                (&defined, &mut left_out.undefined, true),
                (&real, &mut left_out.not_real, false),
            ] {
                if !stays {
                    break;
                }
                for (argument, kind) in class {
                    match condition_verdict(argument, *kind, &substitutions, &unknowns) {
                        Verdict::Broken => {
                            stays = false;
                            break;
                        }
                        Verdict::Holds => {}
                        Verdict::OnParameters(value) => {
                            if defined_class {
                                held.push(value);
                            }
                        }
                        Verdict::UndecidedConstant(value) => {
                            candidate_undecided = true;
                            // A defined condition the arbitrary constants leave undecided
                            // names where the answer holds.
                            if defined_class {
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
        warnings.push(outside_left_out(
            left_out.declared,
            &left_out.declared_words().outside,
        ));
    }
    if kept {
        for (count, reason) in left_out.by_class() {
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
    Checked {
        keep,
        left_out: Some(left_out),
        warnings,
        held: held_conditions,
    }
}

/// The values of one unknown answered through the request's declaration of it and the
/// equation's conditions (see [`check_solutions`]): the note when there is no value or none
/// stays, else one result per survivor from `output` with the warnings joined — what is left
/// out, what could not be checked, and the periodic text when one is given.
pub(crate) fn declared_answer(
    settings: &EvalSettings,
    unknown: &str,
    values: Vec<Ex>,
    periodic: Option<&Text>,
    expr: &Expr,
    holds_where: &mut Vec<Expr>,
    output: impl FnOnce(&str, &[Ex]) -> EngineResponse,
) -> EngineResponse {
    let Some(ctx) = values.first().map(Ex::context) else {
        return super::solve::no_solutions();
    };
    let candidates: Vec<Vec<(&str, &Ex)>> =
        values.iter().map(|value| vec![(unknown, value)]).collect();
    let checked = check_solutions(&ctx, settings, &candidates, expr);
    checked.answer(periodic, settings, holds_where, |keep| {
        let kept: Vec<Ex> = values
            .into_iter()
            .zip(keep)
            .filter_map(|(value, stays)| stays.then_some(value))
            .collect();
        output(unknown, &kept)
    })
}
