//! Check: decides whether a condition holds. The verdict is `true`, `false`, or undecided with a
//! note — "undefined" when a side is undefined, "depends on …" when it fails at some value of its
//! variables, "could not decide" otherwise; the engine echoes the condition as asked for an
//! undecided verdict. A verdict can also locate where the condition holds: `TrueWhere` names the
//! values that must not vanish for the sides to be defined, and `TrueOn` names the pieces of the
//! one variable where an order's sides are real (see [`Verdict`]). A relation with a free
//! variable is decided by a proof that the sides are equal (see [`proves_zero`]) or by what the
//! request's declarations prove — the sign of the sides' difference, then the declared range of
//! the one variable (see [`decide_declared`], [`check_eq`]) — and stays undecided when neither
//! proves it or its negation. An order (`<`, `≤`, `>`, `≥`) is true only when its sides are also
//! proved real for every declared value (see [`where_real`]). A condition joined by `and`/`or`,
//! and a chain, is decided from its parts (see [`decide_joined`]), the declared range of the one
//! free variable cutting the solution sets of the condition and its opposite when the parts
//! leave it open (see [`by_condition`]). A vector or matrix has no symplex tree, so list
//! relations are decided from the shapes.

use std::collections::BTreeSet;

use acas_engine::{Capability, EngineError, EvalSettings, OpKind};
use acas_expr::build::{eq, int, sym};
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head};
use acas_i18n::Text;
use symplex::assumptions::Assumption;
use symplex::eq::Equation;
use symplex::expr::{Ex, SetEx};
use symplex::tree::ExprTree;

use super::conditions::{self, Condition, Kind, condition_sets, intersect_all};
use super::declared::{Declared, complex_for};
use super::matrix::{holds_list, is_matrix};
use super::same_shape_cells;
use crate::context::{
    declare_forced, declared_context, free_names, has_free_variable, new_context, proved_not_real,
    single_var, to_ex,
};

/// The note for a relation with an undefined side.
const UNDEFINED: &str = "undefined";

/// [`UNDEFINED`] as a text.
fn undefined_note() -> Text {
    Text::new("msg-engine-check-undefined", UNDEFINED)
}

/// The note of a relation nothing decides.
fn could_not_decide() -> Text {
    text!("msg-engine-undecided", "could not decide")
}

/// The note for a relation between infinities that no comparison of values decides.
const INFINITE: &str = "both sides are infinite";

/// The note that both sides are infinite.
fn infinite_note() -> Text {
    Text::new("msg-engine-check-infinite", INFINITE)
}

/// A relation's solution set in one variable, as a function pointer (see [`by_range`]).
type SetSolver = fn(&Ex, &Ex) -> SetEx;

/// What Check can do: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Check)]
}

/// The verdict of a Check: the condition holds, it does not hold, or it is undecided. The engine
/// builds the output from it — the `true`/`false` symbol as the one result, or the condition
/// echoed as asked with the note (see [`crate::engine`]).
pub(crate) enum Verdict {
    /// The condition holds.
    True,
    /// The condition holds at every declared value where none of these expressions — never
    /// empty — vanishes: the values its sides need nonzero to be defined.
    TrueWhere(Vec<Expr>),
    /// An order that holds exactly where the one variable `name` lies in one of these pieces —
    /// relations such as `x >= 0` or `0 <= x < 1`, ascending, never empty.
    TrueOn { name: String, pieces: Vec<Expr> },
    /// The condition does not hold.
    False,
    /// Undecided: the note the engine shows with the echoed condition.
    Undecided(Text),
}

/// The verdict of a relation that holds wherever its sides are defined: `TrueWhere` of the
/// values its definedness conditions need nonzero, or `True` when the declarations leave none
/// that can vanish (see [`conditions::holds_only_where`]). Each value is named by its factors
/// (see [`conditions::nonzero_factors`] and [`symbol_factors`]). One that does not convert is not
/// named.
fn true_where_defined(expr: &Expr, settings: &EvalSettings) -> Verdict {
    let nonzero: Vec<Condition> = conditions::of(expr)
        .iter()
        .filter(|condition| {
            condition.kind == Kind::NonZero && has_free_variable(&condition.argument)
        })
        .flat_map(|condition| conditions::nonzero_factors(&condition.argument))
        .map(|factor| conditions::condition(&factor, Kind::NonZero))
        .collect();
    if nonzero.is_empty() {
        return Verdict::True;
    }
    let Ok(ctx) = declared_context(expr, settings) else {
        return Verdict::True;
    };
    let values = conditions::on_parameters(&ctx, &nonzero, &BTreeSet::new());
    let values = values.iter().flat_map(symbol_factors).collect();
    // A sum can simplify to a product there, such as `4*sin(a)^2 - 4` to `-4*cos(a)^2`.
    let named = conditions::holds_only_where(values, &[], settings);
    true_where(
        named
            .iter()
            .flat_map(conditions::nonzero_factors)
            .filter(has_free_variable),
    )
}

/// The verdict of a condition that holds where none of `values` vanishes, each named once.
fn true_where(values: impl IntoIterator<Item = Expr>) -> Verdict {
    let mut named: Vec<Expr> = Vec::new();
    for value in values {
        if !named.contains(&value) {
            named.push(value);
        }
    }
    if named.is_empty() {
        Verdict::True
    } else {
        Verdict::TrueWhere(named)
    }
}

/// The factors of `value` that hold a symbol, so a product names each factor: `x*y` gives `x`
/// and `y`, and `x^2 - y^2` gives `x - y` and `x + y`. A value no factoring splits — a sum that
/// stays whole — is kept as one, expanded.
fn symbol_factors(value: &Ex) -> Vec<Ex> {
    let (_, factors) = value.factor_list_all();
    let factors: Vec<Ex> = factors
        .into_iter()
        .map(|(factor, _)| factor)
        .filter(|factor| !factor.free_symbols().is_empty())
        .collect();
    if factors.is_empty() {
        vec![value.expand()]
    } else {
        factors
    }
}

/// Decides the condition `expr` — a relation (`=` ([`check_equality`]), `≠` ([`check_ne`]), an
/// inequality ([`check_order`])), a chain (the `And` of its two relations, see
/// [`super::piecewise::relations_of`]), or an `And`/`Or` of conditions (see [`decide_joined`]).
/// Every `piecewise` call whose conditions decide is first resolved to its selected value (see
/// [`resolve_all`]); a call left standing on an undefined condition, or a NaN side, makes the
/// relation undecided with [`UNDEFINED`] as the note (see [`super::piecewise`]); anything else
/// undecided carries its note. A non-condition is refused.
pub(crate) fn decide(expr: &Expr, settings: &EvalSettings) -> Result<Verdict, EngineError> {
    let Expr::Node(head, children) = expr else {
        return Err(not_a_relation());
    };
    match head {
        Head::And | Head::Or => return decide_joined(expr, head, children, settings),
        Head::Chain(_) => {
            let relations = super::piecewise::relations_of(expr);
            return decide_joined(expr, &Head::And, &relations, settings);
        }
        _ if !head.is_relation() => return Err(not_a_relation()),
        _ => {}
    }
    let [lhs, rhs] = children.as_slice() else {
        return Err(EngineError::Internal(
            "a relation must have exactly two sides".into(),
        ));
    };
    let lhs = resolve_all(lhs, settings)?;
    let rhs = resolve_all(rhs, settings)?;
    let resolved = Expr::Node(head.clone(), vec![lhs.clone(), rhs.clone()]);
    if super::piecewise::holds_undefined(&resolved, settings) {
        return Ok(Verdict::Undecided(undefined_note()));
    }
    let ctx = declared_context(&resolved, settings)?;
    match head {
        Head::Eq => check_equality(&resolved, &lhs, &rhs, &ctx, settings),
        Head::Ne => check_ne(&resolved, &lhs, &rhs, &ctx, settings),
        Head::Lt | Head::Le | Head::Gt | Head::Ge => {
            check_order(&resolved, &lhs, &rhs, &ctx, settings)
        }
        // Unreachable after the `is_relation` check above, but the match must stay exhaustive.
        _ => Err(not_a_relation()),
    }
}

/// `expr` with every `piecewise` call whose conditions decide resolved to its selected value,
/// bottom-up (so a value is resolved before the call holding it); a call with an undecided
/// condition stays, its values resolved and its conditions left exactly as typed (see
/// [`super::piecewise::resolve_piecewise`]).
fn resolve_all(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    expr.try_map_bottom_up(|node| {
        if let Expr::Node(head, _) = &node
            && super::piecewise::is_piecewise_head(head)
        {
            return super::piecewise::select(&node, settings);
        }
        Ok(node)
    })
}

/// The refusal for an input that is no condition.
fn not_a_relation() -> EngineError {
    EngineError::Unsupported(text!("msg-engine-check-relation", "Check needs a relation"))
}

/// A condition joined by `And`/`Or` — a chain read as the `And` of its two relations: each part
/// decided by [`decide`], the verdicts combined three-valued (see
/// [`super::combine_verdicts`]) — a false part makes an `And` false, a true part an `Or` true,
/// and a `TrueWhere` part counts as true while it carries the values the verdict keeps. A
/// `TrueOn` part counts as undecided with the plain "depends on …" note. Every part is looked
/// at: an `Or` must tell a plain `True` from a `TrueWhere` one. An error in one part is not an
/// error of the whole when another part settles the verdict. Left undecided, [`by_condition`]
/// decides what the declared range of the one free variable proves; otherwise the verdict is
/// undecided with the note of the first undecided part.
fn decide_joined(
    expr: &Expr,
    head: &Head,
    parts: &[Expr],
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    let mut first_note = None;
    let mut first_error = None;
    // Each part as its three-valued verdict and the values a `TrueWhere` carries.
    let mut verdicts: Vec<(Option<bool>, Option<Vec<Expr>>)> = Vec::new();
    for part in parts {
        match decide(part, settings) {
            Ok(Verdict::True) => verdicts.push((Some(true), None)),
            Ok(Verdict::TrueWhere(values)) => verdicts.push((Some(true), Some(values))),
            Ok(Verdict::False) => verdicts.push((Some(false), None)),
            Ok(Verdict::TrueOn { name, .. }) => {
                if first_note.is_none() {
                    first_note = Some(depends_on(&name));
                }
                verdicts.push((None, None));
            }
            Ok(Verdict::Undecided(note)) => {
                if first_note.is_none() {
                    first_note = Some(note);
                }
                verdicts.push((None, None));
            }
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
                verdicts.push((None, None));
            }
        }
    }
    let combined = super::combine_verdicts(head, verdicts.iter().map(|(verdict, _)| *verdict));
    if let Some(holds) = combined {
        if !holds {
            return Ok(Verdict::False);
        }
        return Ok(joined_true(head, expr, &verdicts, settings));
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    if let Some(verdict) = by_condition(expr, settings) {
        return Ok(verdict);
    }
    Ok(Verdict::Undecided(
        first_note.unwrap_or_else(could_not_decide),
    ))
}

/// The verdict of a joined condition its parts prove true. An `And` carries the union of its
/// parts' values, each once in order, or is plain `True` when there are none. An `Or` is plain
/// `True` when one part is, or when [`by_condition`] proves the whole condition over the
/// declared range; otherwise it holds where every `TrueWhere` part holds — the values common to
/// all of them — and is plain `True` when they have none in common.
fn joined_true(
    head: &Head,
    expr: &Expr,
    verdicts: &[(Option<bool>, Option<Vec<Expr>>)],
    settings: &EvalSettings,
) -> Verdict {
    if *head == Head::And {
        let values = verdicts.iter().filter_map(|(_, values)| values.as_ref());
        return true_where(values.flatten().cloned());
    }
    if verdicts
        .iter()
        .any(|(verdict, values)| *verdict == Some(true) && values.is_none())
    {
        return Verdict::True;
    }
    if matches!(by_condition(expr, settings), Some(Verdict::True)) {
        return Verdict::True;
    }
    let parts: Vec<&Vec<Expr>> = verdicts
        .iter()
        .filter_map(|(_, values)| values.as_ref())
        .collect();
    let Some(first) = parts.first() else {
        return Verdict::True;
    };
    let common = first
        .iter()
        .filter(|value| parts[1..].iter().all(|part| part.contains(value)));
    true_where(common.cloned())
}

/// The setup the range steps [`by_range`] and [`by_condition`] share: the one free variable of
/// `expr`, a fresh context declaring it plain real, and its declared range, else the reals —
/// `None` when `expr` has not exactly one free variable, when the declaration fails, or when the
/// variable is declared complex. The context is fresh and the variable plain real because with
/// its request declarations symplex would narrow the solution sets to the range itself and
/// prove nothing.
fn range_setup<'a>(
    expr: &'a Expr,
    settings: &EvalSettings,
) -> Option<(symplex::context::Context, SetEx, &'a str)> {
    let name = single_var(&free_names(expr))?;
    let ctx = new_context();
    declare_forced(&ctx, expr, settings, name, &[Assumption::Real]).ok()?;
    let range = declared_range(&ctx, name, settings)?;
    Some((ctx, range, name))
}

/// The declared range of `name` as a set of `ctx`, else the reals; `None` when it is declared
/// complex.
fn declared_range(
    ctx: &symplex::context::Context,
    name: &str,
    settings: &EvalSettings,
) -> Option<SetEx> {
    match Declared::of(settings, name) {
        Some(declared) => declared.interval(ctx),
        // `Declared::of` returns `None` for an undeclared name and a complex one alike.
        None => (!complex_for(settings, name)).then(|| ctx.reals()),
    }
}

/// The set step of a joined condition its parts leave undecided: the context and range of
/// [`range_setup`] against the solution sets of the condition and of its opposite (see
/// [`opposite`]). The condition is true when the range is a proved subset of its solution set,
/// false when of the opposite's; `None` otherwise. The sets come from
/// [`super::inequality_system::condition_set`], which cuts each relation by its own domain, and
/// only a proved subset concludes anything: an empty intersection proves nothing, since where a
/// side is not real neither set holds the point.
fn by_condition(expr: &Expr, settings: &EvalSettings) -> Option<Verdict> {
    let (ctx, range, name) = range_setup(expr, settings)?;
    let var = ctx.symbol(name);
    // Whether the range is a proved subset of the solution set of `condition`.
    let proves = |condition: &Expr| {
        let Ok((set, _)) = super::inequality_system::condition_set(condition, &ctx, &var, name)
        else {
            return false;
        };
        let set = set.simplify();
        !set.has_unevaluated() && range.is_subset(&set) == Some(true)
    };
    if proves(expr) {
        Some(Verdict::True)
    } else if proves(&opposite(expr)) {
        Some(Verdict::False)
    } else {
        None
    }
}

/// The opposite of a condition: every relation negated (see [`negated_relation`]), `And` and
/// `Or` swapped, a chain the `Or` of its two negated relations (see
/// [`super::piecewise::relations_of`]). Its solution set is where the condition fails.
fn opposite(condition: &Expr) -> Expr {
    match condition {
        Expr::Node(Head::Chain(_), _) => Expr::Node(
            Head::Or,
            super::piecewise::relations_of(condition)
                .iter()
                .map(negated_relation)
                .collect(),
        ),
        Expr::Node(head @ (Head::And | Head::Or), children) => Expr::Node(
            if *head == Head::And {
                Head::Or
            } else {
                Head::And
            },
            children.iter().map(opposite).collect(),
        ),
        Expr::Node(head, _) if head.is_relation() => negated_relation(condition),
        other => other.clone(),
    }
}

/// The relation negated: `=` ↔ `≠`, `<` ↔ `≥`, `≤` ↔ `>`.
fn negated_relation(relation: &Expr) -> Expr {
    let Expr::Node(head, children) = relation else {
        return relation.clone();
    };
    let head = match head {
        Head::Eq => Head::Ne,
        Head::Ne => Head::Eq,
        Head::Lt => Head::Ge,
        Head::Le => Head::Gt,
        Head::Gt => Head::Le,
        Head::Ge => Head::Lt,
        _ => return relation.clone(),
    };
    Expr::Node(head, children.clone())
}

/// `=`: same-shape lists decide cell by cell (see [`check_cells`]), list-free sides between
/// numbers (see [`check_eq`]). Otherwise the shapes decide: false for two vectors, two matrices,
/// or a list node against a list-free, variable-free side (a free variable can still stand for
/// a list); any other mix is undecided with "could not decide".
fn check_equality(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    if let Some(cells) = same_shape_cells(lhs, rhs) {
        return check_cells(&cells, ctx, settings);
    }
    let lhs_list = holds_list(lhs);
    let rhs_list = holds_list(rhs);
    if !lhs_list && !rhs_list {
        return check_eq(expr, lhs, rhs, ctx, settings);
    }
    // An undefined side is no value of any shape. A side that does not convert is left to the
    // shapes, without an error.
    let undefined = |side: &Expr| to_ex(ctx, side).is_ok_and(|converted| is_undefined(&converted));
    if (!lhs_list && undefined(lhs)) || (!rhs_list && undefined(rhs)) {
        return Ok(Verdict::Undecided(undefined_note()));
    }
    // At least one side holds a list, but not two of one shape.
    let same_kind = matches!(
        (lhs, rhs),
        (Expr::Node(Head::Vector, _), Expr::Node(Head::Vector, _))
            | (Expr::Node(Head::Matrix, _), Expr::Node(Head::Matrix, _))
    );
    let node_against_plain = (is_matrix(lhs) && !rhs_list && !has_free_variable(rhs))
        || (is_matrix(rhs) && !lhs_list && !has_free_variable(lhs));
    if same_kind || node_against_plain {
        Ok(Verdict::False)
    } else {
        Ok(Verdict::Undecided(could_not_decide()))
    }
}

/// `=`: a NaN side is undecided with [`UNDEFINED`] — symplex's equality holds on structurally
/// identical values, NaN included, which would call `0/0 = 0/0` true. `Ex::equals` and
/// `Equation::is_identity` decide; an identity that fails at a sample point is undecided with
/// "depends on …", one they leave open is true when [`proves_zero`]. A proved equality holds
/// where the sides are defined (see [`true_where_defined`]). Undecided by the sides, the range
/// may still prove the sides different throughout it (see [`by_range`]) — `=` is then false; the
/// note stays otherwise.
fn check_eq(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx)? else {
        return Ok(Verdict::Undecided(undefined_note()));
    };
    if incomparable(&lhs_ex, &rhs_ex) {
        return Ok(Verdict::Undecided(infinite_note()));
    }
    let difference = lhs_ex.clone() - rhs_ex.clone();
    let equal = lhs_ex.equals(&rhs_ex);
    let identity = Equation::new(lhs_ex, rhs_ex).is_identity();
    if equal == Some(true) || identity == Some(true) {
        return Ok(true_where_defined(expr, settings));
    }
    if equal == Some(false) {
        return Ok(Verdict::False);
    }
    if identity != Some(false) && proves_zero(expr, &difference, ctx) {
        return Ok(true_where_defined(expr, settings));
    }
    if matches!(by_range(expr, settings), Some(Verdict::False)) {
        return Ok(Verdict::False);
    }
    Ok(if identity == Some(false) {
        Verdict::Undecided(depends_note(expr))
    } else {
        Verdict::Undecided(could_not_decide())
    })
}

/// `=` between two lists of one shape: true when every pair of `cells` is, false when one pair
/// is false; otherwise undecided — with [`UNDEFINED`] when one pair is undefined, with "could
/// not decide" otherwise. Each pair goes through [`check_equality`]. When all pairs hold, the
/// verdict carries the union of their values, each once in order (see [`Verdict::TrueWhere`]).
fn check_cells(
    cells: &[(&Expr, &Expr)],
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    let mut all_true = true;
    let mut any_undefined = false;
    let mut values: Vec<Expr> = Vec::new();
    for &(lhs, rhs) in cells {
        let relation = eq(lhs.clone(), rhs.clone());
        match check_equality(&relation, lhs, rhs, ctx, settings)? {
            Verdict::True => {}
            Verdict::TrueWhere(cell_values) => values.extend(cell_values),
            // No order stands between two cells, so this cannot occur.
            Verdict::TrueOn { .. } => all_true = false,
            Verdict::False => return Ok(Verdict::False),
            Verdict::Undecided(note) => {
                all_true = false;
                if note == UNDEFINED {
                    any_undefined = true;
                }
            }
        }
    }
    if all_true {
        Ok(true_where(values))
    } else if any_undefined {
        Ok(Verdict::Undecided(undefined_note()))
    } else {
        Ok(Verdict::Undecided(could_not_decide()))
    }
}

/// Whether `difference`, the left side of the relation `expr` minus its right side, is proven
/// `0`: as it stands or, with an angle function in the relation, once those are expanded (see
/// [`super::trig::expand`]). Symplex's equality test leaves open identities of fractions such
/// as `1/x + 1/y = (x + y)/(x y)` and of angles such as
/// `sin(4x) = (4 sin(x) - 8 sin(x)^3) cos(x)`. Only a proof counts: a difference that stays
/// says nothing.
fn proves_zero(expr: &Expr, difference: &Ex, ctx: &symplex::context::Context) -> bool {
    // Put over one denominator, the numerator vanishes and the denominator does not.
    let vanishes = |value: &Ex| {
        let (numerator, denominator) = value.together().as_numer_denom();
        if numerator.simplify().expand().equals(&ctx.int(0)) != Some(true) {
            return false;
        }
        let denominator = denominator.simplify();
        denominator.is_zero() != Some(true)
            && !matches!(
                denominator.to_tree(),
                ExprTree::NaN | ExprTree::ComplexInfinity
            )
    };
    let has_angle_function = || {
        expr.any(|node| {
            matches!(node, Expr::Node(Head::Fn(name), _)
                if ANGLE_FUNCTIONS.contains(&name.as_str()))
        })
    };
    vanishes(difference)
        || (has_angle_function() && {
            let expanded = super::trig::expand(ctx, difference);
            expanded != *difference && vanishes(&expanded)
        })
}

/// `≠`: with a list on either side, the negation of [`check_equality`]; an undecided `=` keeps its
/// note. Between numbers: a NaN side is undecided with [`UNDEFINED`]; with a free variable,
/// [`decide_declared`] decides what it can prove, else "could not decide"; without one, decided
/// from the sides' equality.
fn check_ne(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    if holds_list(lhs) || holds_list(rhs) {
        let relation = eq(lhs.clone(), rhs.clone());
        return match check_equality(&relation, lhs, rhs, ctx, settings)? {
            Verdict::True | Verdict::TrueWhere(_) => Ok(Verdict::False),
            Verdict::False => Ok(Verdict::True),
            Verdict::Undecided(note) => Ok(Verdict::Undecided(note)),
            // An equality is never an order, so this cannot occur.
            Verdict::TrueOn { .. } => Ok(Verdict::Undecided(could_not_decide())),
        };
    }
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx)? else {
        return Ok(Verdict::Undecided(undefined_note()));
    };
    if incomparable(&lhs_ex, &rhs_ex) {
        return Ok(Verdict::Undecided(infinite_note()));
    }
    if has_free_variable(expr) {
        return Ok(decide_declared(expr, &lhs_ex, &rhs_ex, ctx, settings));
    }
    match lhs_ex.equals(&rhs_ex) {
        Some(true) => Ok(Verdict::False),
        Some(false) => Ok(Verdict::True),
        None if proves_zero(expr, &(lhs_ex - rhs_ex), ctx) => Ok(Verdict::False),
        None => Ok(Verdict::Undecided(could_not_decide())),
    }
}

/// `<`, `≤`, `>`, `≥`: refused when a side is a vector or matrix — vectors and matrices have no
/// order. A side that merely holds a list where a scalar is expected (a node the matrix pass
/// left unevaluated) is undecided with "could not decide". Between numbers: a NaN side is
/// undecided with [`UNDEFINED`]; with a free variable, [`decide_declared`] decides what it can
/// prove, and what holds is true only where the sides are real and defined (see [`where_real`]);
/// without one, symplex's `True`/`False` is the verdict, else equal sides decide (see
/// [`proves_zero`]) or it is "could not decide". A side proved not real (see
/// [`proved_not_real`]) makes the relation false whatever the other side: only real values are
/// ordered, and the difference of the sides can lose what is not real.
fn check_order(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    if is_matrix(lhs) || is_matrix(rhs) {
        return Err(EngineError::Unsupported(text!(
            "msg-engine-check-order",
            "Check cannot order vectors or matrices"
        )));
    }
    if holds_list(lhs) || holds_list(rhs) {
        return Ok(Verdict::Undecided(could_not_decide()));
    }
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx)? else {
        return Ok(Verdict::Undecided(undefined_note()));
    };
    if incomparable(&lhs_ex, &rhs_ex) {
        return Ok(Verdict::Undecided(infinite_note()));
    }
    if proved_not_real(&lhs_ex) || proved_not_real(&rhs_ex) {
        return Ok(Verdict::False);
    }
    if has_free_variable(expr) {
        let verdict = decide_declared(expr, &lhs_ex, &rhs_ex, ctx, settings);
        if !matches!(verdict, Verdict::True) {
            return Ok(verdict);
        }
        let conditions = conditions::of(expr);
        return Ok(where_real(expr, &conditions, settings));
    }
    let simplified = to_ex(ctx, expr)?.simplify();
    match simplified.to_tree() {
        ExprTree::BoolTrue => Ok(Verdict::True),
        ExprTree::BoolFalse => Ok(Verdict::False),
        _ => match expr {
            Expr::Node(head, _) if proves_zero(expr, &(lhs_ex - rhs_ex), ctx) => {
                Ok(of_equal_sides(head))
            }
            _ => Ok(Verdict::Undecided(could_not_decide())),
        },
    }
}

/// The verdict of an ordering or `≠` whose sides are equal: `≥` and `≤` hold, the others do
/// not.
fn of_equal_sides(head: &Head) -> Verdict {
    if matches!(head, Head::Ge | Head::Le) {
        Verdict::True
    } else {
        Verdict::False
    }
}

/// What the declarations prove for a relation with a free variable: by the sign of the sides'
/// difference `d` in the declared context, then by `d` being zero (see [`proves_zero`]), then
/// by the declared range of the one free variable (see [`by_range`]); "could not decide" when
/// none proves the relation or its negation — only a `Some(true)` answer counts, a sign query's
/// `Some(false)` may just mean the value is not real.
fn decide_declared(
    expr: &Expr,
    lhs_ex: &Ex,
    rhs_ex: &Ex,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Verdict {
    let undecided = || Verdict::Undecided(could_not_decide());
    let Expr::Node(head, _) = expr else {
        return undecided();
    };
    let d = (lhs_ex.clone() - rhs_ex.clone()).simplify();
    let positive = d.is_positive() == Some(true);
    let negative = d.is_negative() == Some(true);
    // Certainly positive implies certainly nonnegative, and likewise negative and nonpositive.
    let nonnegative = positive || d.is_nonnegative() == Some(true);
    let nonpositive = negative || d.is_nonpositive() == Some(true);
    // What the sign of the difference proves for the head: the relation holds, or it fails.
    let (holds, fails) = match head {
        Head::Gt => (positive, nonpositive),
        Head::Ge => (nonnegative, negative),
        Head::Lt => (negative, nonnegative),
        Head::Le => (nonpositive, positive),
        Head::Ne => (positive || negative, lhs_ex.equals(rhs_ex) == Some(true)),
        _ => (false, false),
    };
    if holds {
        Verdict::True
    } else if fails {
        Verdict::False
    } else if proves_zero(expr, &d, ctx) {
        of_equal_sides(head)
    } else {
        by_range(expr, settings).unwrap_or_else(undecided)
    }
}

/// The verdict of an order that holds wherever its sides are real and defined. Only the
/// realness conditions — every condition but the definedness ones — decide here: proved by the
/// declarations, they ask nothing; leaving nothing of the declared range, the order is false;
/// undecidable, it is "could not decide". All proved, the order holds where its sides are
/// defined (see [`true_where_defined`]). Unproved and all in the one variable, the pieces where
/// that variable makes every condition hold name where the order is true (see
/// [`realness_in_one`]); in several variables the conditions decide one by one, each in its own
/// variable (see [`by_condition_sets`]).
fn where_real(expr: &Expr, conditions: &[Condition], settings: &EvalSettings) -> Verdict {
    let open: Vec<&Condition> = conditions
        .iter()
        .filter(|condition| {
            condition.kind != Kind::NonZero
                && has_free_variable(&condition.argument)
                && !condition_proved(condition, settings)
        })
        .collect();
    if open.is_empty() {
        return true_where_defined(expr, settings);
    }
    let names: BTreeSet<&str> = open
        .iter()
        .flat_map(|condition| free_names(&condition.argument))
        .collect();
    if let Some(name) = single_var(&names) {
        return realness_in_one(expr, &open, conditions, name, settings);
    }
    let mut verdict = Verdict::True;
    for condition in open {
        let alone = single_var(&free_names(&condition.argument))
            .map(|name| by_condition_sets(&[condition], name, settings));
        match alone {
            Some(Verdict::True) => {}
            // The values where one condition fails settle the verdict whatever the others say.
            Some(Verdict::False) => return Verdict::False,
            Some(Verdict::Undecided(note)) if note != could_not_decide() => {
                return Verdict::Undecided(note);
            }
            _ => verdict = Verdict::Undecided(could_not_decide()),
        }
    }
    if matches!(verdict, Verdict::True) {
        true_where_defined(expr, settings)
    } else {
        verdict
    }
}

/// The unproved realness conditions of an order, all in the one variable `name`: the declared
/// range against their solution sets. Sets leaving nothing of the range make the order false;
/// every set holding the range, none skipped, leaves the order true where its sides are defined
/// (see [`true_where_defined`]); a set leaving out a part of the range gives the pieces where
/// the order holds (see [`true_on_pieces`]); anything undecidable stays "could not decide".
fn realness_in_one(
    expr: &Expr,
    open: &[&Condition],
    conditions: &[Condition],
    name: &str,
    settings: &EvalSettings,
) -> Verdict {
    let undecided = || Verdict::Undecided(could_not_decide());
    let variable = sym(name);
    let Ok(ctx) = declared_context(&variable, settings) else {
        return undecided();
    };
    let Some(range) = declared_range(&ctx, name, settings) else {
        return undecided();
    };
    let var = ctx.symbol(name);
    let Ok((sets, skipped)) = condition_sets(open.iter().copied(), &ctx, &var, name) else {
        return undecided();
    };
    if intersect_all(range.clone(), &sets).is_empty() == Some(true) {
        return Verdict::False;
    }
    let held: Vec<Option<bool>> = sets.iter().map(|set| range.is_subset(set)).collect();
    if !held.contains(&Some(false)) {
        return if skipped.is_none() && held.iter().all(|is_subset| *is_subset == Some(true)) {
            true_where_defined(expr, settings)
        } else {
            undecided()
        };
    }
    true_on_pieces(conditions, name, &ctx, range, &sets, skipped.is_some())
}

/// The pieces where an order holds when its unproved realness conditions share the one variable
/// `name` and one of their sets leaves out part of the declared range: the intersection of the
/// range with those sets and with the sets of the relation's definedness conditions in `name`,
/// written as relations the way Solve writes its pieces (see
/// [`super::inequality::piece_entry`]). The "depends on `name`" note stands when a realness set
/// is skipped, a definedness condition lives in another variable or cannot be listed, or the
/// pieces cannot be drawn; an intersection left empty means the order holds nowhere.
fn true_on_pieces(
    conditions: &[Condition],
    name: &str,
    ctx: &symplex::context::Context,
    range: SetEx,
    sets: &[SetEx],
    skipped: bool,
) -> Verdict {
    let depends = || Verdict::Undecided(depends_on(name));
    if skipped {
        return depends();
    }
    let nonzero: Vec<&Condition> = conditions
        .iter()
        .filter(|condition| condition.kind == Kind::NonZero)
        .collect();
    if nonzero.iter().any(|condition| {
        free_names(&condition.argument)
            .iter()
            .any(|free| *free != name)
    }) {
        return depends();
    }
    let var = ctx.symbol(name);
    let Ok((defined_sets, defined_skipped)) =
        condition_sets(nonzero.iter().copied(), ctx, &var, name)
    else {
        return depends();
    };
    if defined_skipped.is_some() {
        return depends();
    }
    let all: Vec<SetEx> = sets.iter().chain(&defined_sets).cloned().collect();
    let held = intersect_all(range, &all);
    if held.has_unevaluated() {
        return depends();
    }
    let Some(pieces) = held.as_intervals() else {
        return depends();
    };
    if pieces.is_empty() {
        return Verdict::False;
    }
    let Ok(entries) = pieces
        .iter()
        .map(|piece| super::inequality::piece_entry(name, piece, ctx))
        .collect::<Result<Vec<_>, _>>()
    else {
        return depends();
    };
    Verdict::TrueOn {
        name: name.to_owned(),
        pieces: entries,
    }
}

/// Whether the declarations prove the condition: its relation to 0 decided by
/// [`decide_declared`]. One that does not convert is not proved.
fn condition_proved(condition: &Condition, settings: &EvalSettings) -> bool {
    let (argument, zero) = (&condition.argument, int(0));
    let relation = Expr::Node(
        condition.kind.relation_head(),
        vec![argument.clone(), zero.clone()],
    );
    let Ok(ctx) = declared_context(&relation, settings) else {
        return false;
    };
    let Ok(Some((lhs, rhs))) = convert_sides(argument, &zero, &ctx) else {
        return false;
    };
    matches!(
        decide_declared(&relation, &lhs, &rhs, &ctx, settings),
        Verdict::True
    )
}

/// The declared range of `name` against the solution sets of `conditions`, all in that one
/// variable: true when every set holds the range, false when they leave nothing of it, and
/// undecided otherwise — naming the variable when a set leaves out a part of the range. The
/// context holds the request's declarations, so that `2n + 1` has no zero for an integer `n`.
fn by_condition_sets(conditions: &[&Condition], name: &str, settings: &EvalSettings) -> Verdict {
    let undecided = || Verdict::Undecided(could_not_decide());
    let variable = sym(name);
    let Ok(ctx) = declared_context(&variable, settings) else {
        return undecided();
    };
    let Some(range) = declared_range(&ctx, name, settings) else {
        return undecided();
    };
    let Ok((sets, skipped)) =
        condition_sets(conditions.iter().copied(), &ctx, &ctx.symbol(name), name)
    else {
        return undecided();
    };
    if intersect_all(range.clone(), &sets).is_empty() == Some(true) {
        return Verdict::False;
    }
    let held: Vec<Option<bool>> = sets.iter().map(|set| range.is_subset(set)).collect();
    if held.contains(&Some(false)) {
        Verdict::Undecided(depends_note(&variable))
    } else if skipped.is_none() && held.iter().all(|is_subset| *is_subset == Some(true)) {
        Verdict::True
    } else {
        undecided()
    }
}

/// The range step: with exactly one free variable, its declared range against the solution sets
/// of the relation and its negation, solved in a fresh context where the variable is plain real —
/// with its request declarations symplex would narrow the sets to the range itself and prove
/// nothing. An inequality is true when the range is a proved subset of its set, false when of
/// its negation's; `≠` holds and `=` fails when the sides differ throughout the range; `None`
/// otherwise. An unevaluated set or an undecided set operation proves
/// nothing, and neither does an empty intersection: where a side is not real, neither set holds
/// the point.
fn by_range(expr: &Expr, settings: &EvalSettings) -> Option<Verdict> {
    let Expr::Node(head, children) = expr else {
        return None;
    };
    let [lhs, rhs] = children.as_slice() else {
        return None;
    };
    let (ctx, range, name) = range_setup(expr, settings)?;
    let d = (to_ex(&ctx, lhs).ok()? - to_ex(&ctx, rhs).ok()?).simplify();
    let var = ctx.symbol(name);
    // Whether the range is a proved subset of the set `solve` gives.
    let proves = |solve: SetSolver| {
        let set = solve(&d, &var);
        !set.has_unevaluated() && range.is_subset(&set) == Some(true)
    };
    let differ = || proves(Ex::solve_lt) || proves(Ex::solve_gt);
    let (holds, fails): (SetSolver, SetSolver) = match head {
        Head::Ne => return differ().then_some(Verdict::True),
        Head::Eq => return differ().then_some(Verdict::False),
        Head::Lt => (Ex::solve_lt, Ex::solve_ge),
        Head::Le => (Ex::solve_le, Ex::solve_gt),
        Head::Gt => (Ex::solve_gt, Ex::solve_le),
        Head::Ge => (Ex::solve_ge, Ex::solve_lt),
        _ => return None,
    };
    if proves(holds) {
        Some(Verdict::True)
    } else if proves(fails) {
        Some(Verdict::False)
    } else {
        None
    }
}

/// Whether a converted side is NaN — an undefined value (`0/0`, `inf - inf`, `x + 0/0`) that no
/// relation decides. Conversion alone yields NaN. Complex infinity (`1/0`) and `inf` are values,
/// not undefined.
pub(crate) fn is_undefined(side: &Ex) -> bool {
    side.to_tree() == ExprTree::NaN
}

/// Whether both sides are infinite in a way that leaves open which is larger, or whether they
/// are equal: infinities of one sign, or the undirected infinity against any infinity. `inf`
/// against `-inf` is not such a pair.
fn incomparable(lhs: &Ex, rhs: &Ex) -> bool {
    match (infinity(&lhs.to_tree()), infinity(&rhs.to_tree())) {
        (Some(lhs), Some(rhs)) => lhs == rhs || [lhs, rhs].contains(&ExprTree::ComplexInfinity),
        _ => false,
    }
}

/// The infinity a converted side is, or the one a sum holds as a term (`x + inf`).
fn infinity(tree: &ExprTree) -> Option<ExprTree> {
    match tree {
        ExprTree::Infinity | ExprTree::NegInfinity | ExprTree::ComplexInfinity => {
            Some(tree.clone())
        }
        ExprTree::Add { terms } => terms.iter().find_map(infinity),
        _ => None,
    }
}

/// Converts both sides of a relation; `None` when either side is NaN, so the caller is
/// undecided with [`UNDEFINED`].
fn convert_sides(
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
) -> Result<Option<(Ex, Ex)>, EngineError> {
    let lhs_ex = to_ex(ctx, lhs)?;
    let rhs_ex = to_ex(ctx, rhs)?;
    if is_undefined(&lhs_ex) || is_undefined(&rhs_ex) {
        return Ok(None);
    }
    Ok(Some((lhs_ex, rhs_ex)))
}

/// The "depends on …" note for the given variable names, comma-separated.
pub(crate) fn depends_on(names: &str) -> Text {
    text!("msg-engine-depends", "depends on {names}", names)
}

/// The "depends on …" note: the relation's free variables, alphabetically, comma-separated.
fn depends_note(expr: &Expr) -> Text {
    let names: Vec<&str> = free_names(expr).into_iter().collect();
    depends_on(&names.join(", "))
}
