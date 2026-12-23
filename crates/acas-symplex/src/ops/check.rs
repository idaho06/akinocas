//! Check: decides whether a relation holds. The verdict is `true`, `false`, or undecided with a
//! note — "undefined" when a side is undefined, "depends on …" when it fails at some value of its
//! variables, "could not decide" otherwise; the engine echoes the relation as asked for an
//! undecided verdict. A vector or matrix has no symplex tree, so list relations are decided from
//! the shapes.

use acas_engine::{Capability, EngineError, EvalSettings, OpKind};
use acas_expr::build::eq;
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head};
use symplex::eq::Equation;
use symplex::expr::Ex;
use symplex::tree::ExprTree;

use super::matrix::is_matrix;
use super::same_shape_cells;
use crate::context::{declared_context, free_names, has_free_variable, to_ex};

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
        Head::Eq => check_equality(expr, lhs, rhs, &ctx, settings),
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
    let undefined =
        |side: &Expr| to_ex(ctx, side, settings).is_ok_and(|converted| is_undefined(&converted));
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
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx, settings)? else {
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
    settings: &EvalSettings,
) -> Result<Verdict, EngineError> {
    let mut all_true = true;
    let mut any_undefined = false;
    for &(lhs, rhs) in cells {
        let relation = eq(lhs.clone(), rhs.clone());
        match check_equality(&relation, lhs, rhs, ctx, settings)? {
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
/// its note. Between numbers: a NaN side is undecided with [`UNDEFINED`], a free variable with
/// "could not decide"; otherwise decided from the sides' equality.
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
            Verdict::True => Ok(Verdict::False),
            Verdict::False => Ok(Verdict::True),
            Verdict::Undecided(note) => Ok(Verdict::Undecided(note)),
        };
    }
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx, settings)? else {
        return Ok(Verdict::Undecided(UNDEFINED.to_owned()));
    };
    if has_free_variable(expr) {
        return Ok(Verdict::Undecided("could not decide".to_owned()));
    }
    match lhs_ex.equals(&rhs_ex) {
        Some(true) => Ok(Verdict::False),
        Some(false) => Ok(Verdict::True),
        None => Ok(Verdict::Undecided("could not decide".to_owned())),
    }
}

/// `<`, `≤`, `>`, `≥`: refused when a side holds a list — vectors and matrices have no order.
/// Between numbers: a NaN side is undecided with [`UNDEFINED`], a free variable with "could not
/// decide"; otherwise symplex's `True`/`False` is the verdict, anything else undecided with
/// "could not decide".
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
    if convert_sides(lhs, rhs, ctx, settings)?.is_none() {
        return Ok(Verdict::Undecided(UNDEFINED.to_owned()));
    }
    if has_free_variable(expr) {
        return Ok(Verdict::Undecided("could not decide".to_owned()));
    }
    let simplified = to_ex(ctx, expr, settings)?.simplify();
    match simplified.to_tree() {
        ExprTree::BoolTrue => Ok(Verdict::True),
        ExprTree::BoolFalse => Ok(Verdict::False),
        _ => Ok(Verdict::Undecided("could not decide".to_owned())),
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
    settings: &EvalSettings,
) -> Result<Option<(Ex, Ex)>, EngineError> {
    let lhs_ex = to_ex(ctx, lhs, settings)?;
    let rhs_ex = to_ex(ctx, rhs, settings)?;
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
