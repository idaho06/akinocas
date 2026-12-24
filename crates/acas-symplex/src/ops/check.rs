//! Check: decides whether a relation holds. The verdict is `true`, `false`, or undecided with a
//! note — "undefined" when a side is undefined, "depends on …" when it fails at some value of its
//! variables, "could not decide" otherwise; the engine echoes the relation as asked for an
//! undecided verdict. A relation with a free variable is decided from what the request's
//! declarations prove — the sign of the sides' difference, then the declared range of the one
//! variable (see [`decide_declared`]) — and stays undecided when they prove neither it nor its
//! negation. A vector or matrix has no symplex tree, so list relations are decided from the
//! shapes.

use acas_engine::{Capability, Domain, EngineError, EvalSettings, OpKind, VarDomain};
use acas_expr::build::eq;
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head};
use symplex::IntervalKind;
use symplex::assumptions::Assumption;
use symplex::eq::Equation;
use symplex::expr::{Ex, SetEx};
use symplex::tree::ExprTree;

use super::declared::Declared;
use super::matrix::is_matrix;
use super::same_shape_cells;
use crate::context::{
    declare_forced, declared_context, free_names, has_free_variable, new_context, single_var, to_ex,
};

/// The note for a relation with an undefined side.
const UNDEFINED: &str = "undefined";

/// What Check can do: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Check)]
}

/// The verdict of a Check: the relation holds, it does not hold, or it is undecided. The engine
/// builds the output from it — the `true`/`false` symbol as the one result, or the relation
/// echoed as asked with the note (see [`crate::engine`]).
pub(crate) enum Verdict {
    /// The relation holds.
    True,
    /// The relation does not hold.
    False,
    /// Undecided: the note the engine shows with the echoed relation.
    Undecided(String),
}

/// Decides the relation `expr` — `=` ([`check_equality`]), `≠` ([`check_ne`]), an inequality
/// ([`check_order`]). A NaN side is undecided with [`UNDEFINED`] as the note; anything else
/// undecided carries its note. A non-relation is refused.
pub(crate) fn decide(expr: &Expr, settings: &EvalSettings) -> Result<Verdict, EngineError> {
    let Expr::Node(head, children) = expr else {
        return Err(not_a_relation());
    };
    if !head.is_relation() {
        return Err(not_a_relation());
    }
    let [lhs, rhs] = children.as_slice() else {
        return Err(EngineError::Internal(
            "a relation must have exactly two sides".into(),
        ));
    };
    let ctx = declared_context(expr, settings)?;
    match head {
        Head::Eq => check_equality(expr, lhs, rhs, &ctx),
        Head::Ne => check_ne(expr, lhs, rhs, &ctx, settings),
        Head::Lt | Head::Le | Head::Gt | Head::Ge => check_order(expr, lhs, rhs, &ctx, settings),
        // Unreachable after the `is_relation` check above, but the match must stay exhaustive.
        _ => Err(not_a_relation()),
    }
}

/// The refusal for an input that is not a relation.
fn not_a_relation() -> EngineError {
    EngineError::Unsupported("Check needs a relation".into())
}

/// Whether `expr` is or contains a vector or matrix node, a value with no symplex tree.
fn holds_list(expr: &Expr) -> bool {
    expr.any(is_matrix)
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
) -> Result<Verdict, EngineError> {
    if let Some(cells) = same_shape_cells(lhs, rhs) {
        return check_cells(&cells, ctx);
    }
    let lhs_list = holds_list(lhs);
    let rhs_list = holds_list(rhs);
    if !lhs_list && !rhs_list {
        return check_eq(expr, lhs, rhs, ctx);
    }
    // An undefined side is no value of any shape. A side that does not convert is left to the
    // shapes, without an error.
    let undefined = |side: &Expr| to_ex(ctx, side).is_ok_and(|converted| is_undefined(&converted));
    if (!lhs_list && undefined(lhs)) || (!rhs_list && undefined(rhs)) {
        return Ok(Verdict::Undecided(UNDEFINED.to_owned()));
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
        Ok(Verdict::Undecided("could not decide".to_owned()))
    }
}

/// `=`: a NaN side is undecided with [`UNDEFINED`] — symplex's equality holds on structurally
/// identical values, NaN included, which would call `0/0 = 0/0` true. `Ex::equals` and
/// `Equation::is_identity` decide; an identity that fails at a sample point is undecided with
/// "depends on …", one they leave open is true when [`expands_to_zero`].
fn check_eq(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
) -> Result<Verdict, EngineError> {
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx)? else {
        return Ok(Verdict::Undecided(UNDEFINED.to_owned()));
    };
    let difference = lhs_ex.clone() - rhs_ex.clone();
    let equal = lhs_ex.equals(&rhs_ex);
    let identity = Equation::new(lhs_ex, rhs_ex).is_identity();
    if equal == Some(true) || identity == Some(true) {
        Ok(Verdict::True)
    } else if equal == Some(false) {
        Ok(Verdict::False)
    } else if identity == Some(false) {
        Ok(Verdict::Undecided(depends_note(expr)))
    } else if expands_to_zero(expr, &difference, ctx) {
        Ok(Verdict::True)
    } else {
        Ok(Verdict::Undecided("could not decide".to_owned()))
    }
}

/// `=` between two lists of one shape: true when every pair of `cells` is, false when one pair
/// is false; otherwise undecided — with [`UNDEFINED`] when one pair is undefined, with "could
/// not decide" otherwise. Each pair goes through [`check_equality`].
fn check_cells(
    cells: &[(&Expr, &Expr)],
    ctx: &symplex::context::Context,
) -> Result<Verdict, EngineError> {
    let mut all_true = true;
    let mut any_undefined = false;
    for &(lhs, rhs) in cells {
        let relation = eq(lhs.clone(), rhs.clone());
        match check_equality(&relation, lhs, rhs, ctx)? {
            Verdict::True => {}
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
        Ok(Verdict::True)
    } else if any_undefined {
        Ok(Verdict::Undecided(UNDEFINED.to_owned()))
    } else {
        Ok(Verdict::Undecided("could not decide".to_owned()))
    }
}

/// Whether `difference`, the left side of the trigonometric relation `expr` minus its right
/// side, is `0` once its angle functions are expanded (see [`super::trig::expand`]). Symplex's
/// equality test leaves open identities such as `sin(4x) = (4 sin(x) - 8 sin(x)^3) cos(x)`.
/// Only a proof of equality counts: a difference that stays says nothing.
fn expands_to_zero(expr: &Expr, difference: &Ex, ctx: &symplex::context::Context) -> bool {
    let has_angle_function = expr.any(|node| {
        matches!(node, Expr::Node(Head::Fn(name), _)
            if ANGLE_FUNCTIONS.contains(&name.as_str()))
    });
    has_angle_function
        && super::trig::expand(ctx, difference)
            .expand()
            .equals(&ctx.int(0))
            == Some(true)
}

/// `≠`: with a list on either side, the negation of [`check_equality`]; an undecided `=` keeps
/// its note. Between numbers: a NaN side is undecided with [`UNDEFINED`]; with a free variable,
/// [`decide_declared`] decides what the declarations prove, else "could not decide"; without
/// one, decided from the sides' equality.
fn check_ne(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    if holds_list(lhs) || holds_list(rhs) {
        let relation = eq(lhs.clone(), rhs.clone());
        return match check_equality(&relation, lhs, rhs, ctx)? {
            Verdict::True => Ok(Verdict::False),
            Verdict::False => Ok(Verdict::True),
            Verdict::Undecided(note) => Ok(Verdict::Undecided(note)),
        };
    }
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx)? else {
        return Ok(Verdict::Undecided(UNDEFINED.to_owned()));
    };
    if has_free_variable(expr) {
        return Ok(decide_declared(expr, lhs, rhs, &lhs_ex, &rhs_ex, settings)
            .unwrap_or_else(|| Verdict::Undecided("could not decide".to_owned())));
    }
    match lhs_ex.equals(&rhs_ex) {
        Some(true) => Ok(Verdict::False),
        Some(false) => Ok(Verdict::True),
        None => Ok(Verdict::Undecided("could not decide".to_owned())),
    }
}

/// `<`, `≤`, `>`, `≥`: refused when a side holds a list — vectors and matrices have no order.
/// Between numbers: a NaN side is undecided with [`UNDEFINED`]; with a free variable,
/// [`decide_declared`] decides what the declarations prove, else "could not decide"; without
/// one, symplex's `True`/`False` is the verdict, anything else "could not decide".
fn check_order(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    if holds_list(lhs) || holds_list(rhs) {
        return Err(EngineError::Unsupported(
            "Check cannot order vectors or matrices".into(),
        ));
    }
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx)? else {
        return Ok(Verdict::Undecided(UNDEFINED.to_owned()));
    };
    if has_free_variable(expr) {
        return Ok(decide_declared(expr, lhs, rhs, &lhs_ex, &rhs_ex, settings)
            .unwrap_or_else(|| Verdict::Undecided("could not decide".to_owned())));
    }
    let simplified = to_ex(ctx, expr)?.simplify();
    match simplified.to_tree() {
        ExprTree::BoolTrue => Ok(Verdict::True),
        ExprTree::BoolFalse => Ok(Verdict::False),
        _ => Ok(Verdict::Undecided("could not decide".to_owned())),
    }
}

/// What the declarations prove for a relation with a free variable: by the sign of the sides'
/// difference `d` in the declared context, then by the declared range of the one free variable
/// (see [`by_range`]). `None` when neither proves the relation or its negation — only a
/// `Some(true)` answer counts, a sign query's `Some(false)` may just mean the value is not real.
fn decide_declared(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    lhs_ex: &Ex,
    rhs_ex: &Ex,
    settings: &EvalSettings,
) -> Option<Verdict> {
    let Expr::Node(head, _) = expr else {
        return None;
    };
    let d = (lhs_ex.clone() - rhs_ex.clone()).simplify();
    let positive = d.is_positive() == Some(true);
    let negative = d.is_negative() == Some(true);
    let nonnegative = d.is_nonnegative() == Some(true);
    let nonpositive = d.is_nonpositive() == Some(true);
    let by_sign = match head {
        Head::Gt if positive => Some(Verdict::True),
        Head::Gt if negative || nonpositive => Some(Verdict::False),
        Head::Ge if positive || nonnegative => Some(Verdict::True),
        Head::Ge if negative => Some(Verdict::False),
        Head::Lt if negative => Some(Verdict::True),
        Head::Lt if positive || nonnegative => Some(Verdict::False),
        Head::Le if negative || nonpositive => Some(Verdict::True),
        Head::Le if positive => Some(Verdict::False),
        Head::Ne if positive || negative => Some(Verdict::True),
        Head::Ne if lhs_ex.equals(rhs_ex) == Some(true) => Some(Verdict::False),
        _ => None,
    };
    by_sign.or_else(|| by_range(head, expr, lhs, rhs, settings))
}

/// The range step: with exactly one free variable, its declared range against the solution sets
/// of the relation and its negation, solved in a fresh context where the variable is plain real —
/// with its request declarations symplex would narrow the sets to the range itself and prove
/// nothing. True when the range is a proved subset of the relation's set, false when of the
/// negation's; `None` otherwise. An unevaluated set or an undecided set operation proves
/// nothing, and neither does an empty intersection: where a side is not real, neither set holds
/// the point.
fn by_range(
    head: &Head,
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    settings: &EvalSettings,
) -> Option<Verdict> {
    let name = single_var(&free_names(expr))?;
    let ctx = new_context();
    declare_forced(&ctx, expr, settings, name, &[Assumption::Real]).ok()?;
    let range = match Declared::of(settings, name) {
        Some(declared) => declared.interval(&ctx)?,
        None => {
            // `Declared::of` returns `None` for an undeclared name and a complex one alike.
            let complex = settings.domain == Domain::Complex
                || settings
                    .assumptions
                    .iter()
                    .any(|a| a.var.as_str() == name && matches!(a.domain, VarDomain::Complex));
            if complex {
                return None;
            }
            ctx.interval(&ctx.neg_infinity(), &ctx.infinity(), IntervalKind::Open)
        }
    };
    let d = (to_ex(&ctx, lhs).ok()? - to_ex(&ctx, rhs).ok()?).simplify();
    let var = ctx.symbol(name);
    // A proved subset test on an evaluated set; anything else decides nothing.
    let within = |set: &SetEx| !set.has_unevaluated() && range.is_subset(set) == Some(true);
    match head {
        Head::Ne => {
            (within(&d.solve_lt(&var)) || within(&d.solve_gt(&var))).then_some(Verdict::True)
        }
        Head::Lt | Head::Le | Head::Gt | Head::Ge => {
            let (set, negation) = match head {
                Head::Lt => (d.solve_lt(&var), d.solve_ge(&var)),
                Head::Le => (d.solve_le(&var), d.solve_gt(&var)),
                Head::Gt => (d.solve_gt(&var), d.solve_le(&var)),
                _ => (d.solve_ge(&var), d.solve_lt(&var)),
            };
            if within(&set) {
                Some(Verdict::True)
            } else if within(&negation) {
                Some(Verdict::False)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Whether a converted side is NaN — an undefined value (`0/0`, `inf - inf`, `x + 0/0`) that no
/// relation decides. Conversion alone yields NaN. Complex infinity (`1/0`) and `inf` are values,
/// not undefined.
pub(crate) fn is_undefined(side: &Ex) -> bool {
    side.to_tree() == ExprTree::NaN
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

/// The "depends on …" note: the relation's free variables, alphabetically, comma-separated.
fn depends_note(expr: &Expr) -> String {
    let names: Vec<&str> = free_names(expr).into_iter().collect();
    format!("depends on {}", names.join(", "))
}
