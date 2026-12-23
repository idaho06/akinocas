//! Check: decides whether a relation holds. The verdict is `true`, `false`, or the relation
//! echoed unchanged with a note — "undefined" when a side is undefined, "depends on …" when it
//! fails at some value of its variables, "could not decide" otherwise. A vector or matrix has no
//! symplex tree, so list relations are decided from the shapes.

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::{eq, sym};
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head};
use symplex::eq::Equation;
use symplex::expr::Ex;
use symplex::tree::ExprTree;

use super::matrix::is_matrix;
use super::{any_node, same_shape_cells};
use crate::context::{declared_context, free_names, has_free_variable, to_ex};

/// The note for a relation with an undefined side.
const UNDEFINED: &str = "undefined";

/// What Check can do: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Check)]
}

/// Decides the relation `expr` — `=` ([`check_equality`]), `≠` ([`check_ne`]), an inequality
/// ([`check_order`]). A NaN side echoes [`UNDEFINED`]; anything else undecided is echoed with a
/// note. A non-relation is refused.
pub(crate) fn run(expr: &Expr, settings: &EvalSettings) -> EngineResponse {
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
    any_node(expr, &is_matrix)
}

/// `=`: same-shape lists decide cell by cell (see [`check_cells`]), list-free sides between
/// numbers (see [`check_eq`]). Otherwise the shapes decide: false for two vectors, two matrices,
/// or a list node against a list-free, variable-free side (a free variable can still stand for
/// a list); any other mix echoes "could not decide".
fn check_equality(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    if let Some(cells) = same_shape_cells(lhs, rhs) {
        return check_cells(expr, &cells, ctx, settings);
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
        return echo(expr, UNDEFINED);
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
        verdict(false)
    } else {
        echo(expr, "could not decide")
    }
}

/// `=`: a NaN side echoes [`UNDEFINED`] — symplex's equality holds on structurally identical
/// values, NaN included, which would call `0/0 = 0/0` true. `Ex::equals` and
/// `Equation::is_identity` decide; an identity that fails at a sample point echoes
/// "depends on …", one they leave open is true when [`expands_to_zero`].
fn check_eq(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx, settings)? else {
        return echo(expr, UNDEFINED);
    };
    let difference = lhs_ex.clone() - rhs_ex.clone();
    let equal = lhs_ex.equals(&rhs_ex);
    let identity = Equation::new(lhs_ex, rhs_ex).is_identity();
    if equal == Some(true) || identity == Some(true) {
        verdict(true)
    } else if equal == Some(false) {
        verdict(false)
    } else if identity == Some(false) {
        echo(expr, &depends_note(expr))
    } else if expands_to_zero(expr, &difference, ctx) {
        verdict(true)
    } else {
        echo(expr, "could not decide")
    }
}

/// `=` between two lists of one shape: true when every pair of `cells` is, false when one pair
/// is false; else [`UNDEFINED`] when one pair is undefined, else undecided. Each pair goes
/// through [`check_equality`].
fn check_cells(
    expr: &Expr,
    cells: &[(&Expr, &Expr)],
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    let mut all_true = true;
    let mut any_undefined = false;
    for &(lhs, rhs) in cells {
        let relation = eq(lhs.clone(), rhs.clone());
        let output = check_equality(&relation, lhs, rhs, ctx, settings)?;
        match verdict_of(&output) {
            Some(true) => {}
            Some(false) => return verdict(false),
            None => {
                all_true = false;
                if output.note.as_deref() == Some(UNDEFINED) {
                    any_undefined = true;
                }
            }
        }
    }
    if all_true {
        verdict(true)
    } else if any_undefined {
        echo(expr, UNDEFINED)
    } else {
        echo(expr, "could not decide")
    }
}

/// Whether `difference`, the left side of the trigonometric relation `expr` minus its right
/// side, is `0` once its angle functions are expanded (see [`super::trig::expand`]). Symplex's
/// equality test leaves open identities such as `sin(4x) = (4 sin(x) - 8 sin(x)^3) cos(x)`.
/// Only a proof of equality counts: a difference that stays says nothing.
fn expands_to_zero(expr: &Expr, difference: &Ex, ctx: &symplex::context::Context) -> bool {
    let has_angle_function = any_node(expr, &|node| {
        matches!(node, Expr::Node(Head::Fn(name), _)
            if ANGLE_FUNCTIONS.contains(&name.as_str()))
    });
    has_angle_function
        && super::trig::expand(ctx, difference)
            .expand()
            .equals(&ctx.int(0))
            == Some(true)
}

/// `≠`: with a list on either side, the negation of [`check_equality`]; an undecided `=` echoes
/// with the same note. Between numbers: a NaN side echoes [`UNDEFINED`], a free variable "could
/// not decide"; otherwise decided from the sides' equality.
fn check_ne(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    if holds_list(lhs) || holds_list(rhs) {
        let relation = eq(lhs.clone(), rhs.clone());
        let output = check_equality(&relation, lhs, rhs, ctx, settings)?;
        return match verdict_of(&output) {
            Some(true) => verdict(false),
            Some(false) => verdict(true),
            None => echo(expr, output.note.as_deref().unwrap_or("could not decide")),
        };
    }
    let Some((lhs_ex, rhs_ex)) = convert_sides(lhs, rhs, ctx, settings)? else {
        return echo(expr, UNDEFINED);
    };
    if has_free_variable(expr) {
        return echo(expr, "could not decide");
    }
    match lhs_ex.equals(&rhs_ex) {
        Some(true) => verdict(false),
        Some(false) => verdict(true),
        None => echo(expr, "could not decide"),
    }
}

/// `<`, `≤`, `>`, `≥`: refused when a side holds a list — vectors and matrices have no order.
/// Between numbers: a NaN side echoes [`UNDEFINED`], a free variable "could not decide";
/// otherwise symplex's `True`/`False` is the verdict, anything else echoes "could not decide".
fn check_order(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    if holds_list(lhs) || holds_list(rhs) {
        return Err(EngineError::Unsupported(
            "Check cannot order vectors or matrices".into(),
        ));
    }
    if convert_sides(lhs, rhs, ctx, settings)?.is_none() {
        return echo(expr, UNDEFINED);
    }
    if has_free_variable(expr) {
        return echo(expr, "could not decide");
    }
    let simplified = to_ex(ctx, expr, settings)?.simplify();
    match simplified.to_tree() {
        ExprTree::BoolTrue => verdict(true),
        ExprTree::BoolFalse => verdict(false),
        _ => echo(expr, "could not decide"),
    }
}

/// Whether a converted side is NaN — an undefined value (`0/0`, `inf - inf`, `x + 0/0`) that no
/// relation decides. Conversion alone yields NaN. Complex infinity (`1/0`) and `inf` are values,
/// not undefined.
pub(crate) fn is_undefined(side: &Ex) -> bool {
    side.to_tree() == ExprTree::NaN
}

/// Converts both sides of a relation; `None` when either side is NaN, so the caller echoes
/// [`UNDEFINED`].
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

/// A decided verdict as the `true`/`false` symbol.
fn verdict(ok: bool) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![sym(if ok { "true" } else { "false" })],
        note: None,
        warning: None,
    })
}

/// Whether the relation of a Check `output` holds; `None` when it is undecided, which is an echo
/// with a note.
pub(crate) fn verdict_of(output: &EngineOutput) -> Option<bool> {
    match (&output.note, output.results.as_slice()) {
        (None, [result]) => Some(*result == sym("true")),
        _ => None,
    }
}

/// The relation echoed unchanged, with `note`.
fn echo(expr: &Expr, note: &str) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expr.clone()],
        note: Some(note.to_owned()),
        warning: None,
    })
}
