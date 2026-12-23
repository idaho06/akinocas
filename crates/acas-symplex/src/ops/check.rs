//! Check: decides whether a relation holds. The verdict is `true`, `false`, or the
//! relation echoed unchanged with a note
//! — "undefined" when a side is undefined, "depends on …" when it fails at some value of its
//! variables, "could not decide" otherwise.

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::{eq, sym};
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head};
use symplex::eq::Equation;
use symplex::expr::Ex;
use symplex::tree::ExprTree;

use super::{any_node, same_shape_cells};
use crate::context::{declared_context, free_names, has_free_variable, to_ex};

/// What Check can do: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Check)]
}

/// Decides the relation `expr`: `=`, cell by cell between vectors or matrices of one shape,
/// `≠` between numbers, and inequalities between numbers are decided; a side that converts to
/// NaN echoes the relation with "undefined", anything else undecided is echoed with a note.
/// Anything that is not a relation is refused.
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
    if *head == Head::Eq
        && let Some(cells) = same_shape_cells(lhs, rhs)
    {
        return check_cells(expr, &cells, &ctx, settings);
    }
    match head {
        Head::Eq => check_eq(expr, lhs, rhs, &ctx, settings),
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

/// `=`: a side that converts to NaN echoes the relation with "undefined"; symplex's equality
/// succeeds on structurally identical values, NaN included, which would call `0/0 = 0/0` true.
/// `Ex::equals` and `Equation::is_identity` on the two sides decide; an identity
/// that fails at a sample point is echoed with "depends on …", and one they leave open is
/// true when [`expands_to_zero`].
fn check_eq(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    let lhs_ex = to_ex(ctx, lhs, settings)?;
    let rhs_ex = to_ex(ctx, rhs, settings)?;
    if is_undefined(&lhs_ex) || is_undefined(&rhs_ex) {
        return echo(expr, "undefined");
    }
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

/// `=` between two vectors or matrices of one shape: true when every pair of `cells` is, false
/// when one pair is false, whatever the others are; else "undefined" when one pair is undefined,
/// and else undecided.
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
        let output = match same_shape_cells(lhs, rhs) {
            Some(inner) => check_cells(&relation, &inner, ctx, settings)?,
            None => check_eq(&relation, lhs, rhs, ctx, settings)?,
        };
        match verdict_of(&output) {
            Some(true) => {}
            Some(false) => return verdict(false),
            None => {
                all_true = false;
                if output.note.as_deref() == Some("undefined") {
                    any_undefined = true;
                }
            }
        }
    }
    if all_true {
        verdict(true)
    } else if any_undefined {
        echo(expr, "undefined")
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

/// `≠`: a side that converts to NaN echoes the relation with "undefined", before the
/// free-variable test, since `x + 0/0` is undefined whatever `x` is. Otherwise decided from the
/// equality of the two sides, and only between numbers — with a free variable the relation is
/// echoed with "could not decide".
fn check_ne(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    let lhs_ex = to_ex(ctx, lhs, settings)?;
    let rhs_ex = to_ex(ctx, rhs, settings)?;
    if is_undefined(&lhs_ex) || is_undefined(&rhs_ex) {
        return echo(expr, "undefined");
    }
    if has_free_variable(expr) {
        return echo(expr, "could not decide");
    }
    match lhs_ex.equals(&rhs_ex) {
        Some(true) => verdict(false),
        Some(false) => verdict(true),
        None => echo(expr, "could not decide"),
    }
}

/// `<`, `≤`, `>`, `≥`: a side that converts to NaN echoes the relation with "undefined", before
/// the free-variable test. Otherwise only between numbers, where the whole relation is converted
/// and simplified — symplex's boolean `True`/`False` is the verdict. Otherwise the relation is
/// echoed with "could not decide".
fn check_order(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    let lhs_ex = to_ex(ctx, lhs, settings)?;
    let rhs_ex = to_ex(ctx, rhs, settings)?;
    if is_undefined(&lhs_ex) || is_undefined(&rhs_ex) {
        return echo(expr, "undefined");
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

/// Whether a converted side is NaN: an undefined value (`0/0`, `inf - inf`, `x + 0/0`), which no
/// relation decides. Conversion alone yields NaN, so no `simplify` is needed. Complex infinity
/// (`1/0`) and `inf` are values and are not undefined.
pub(crate) fn is_undefined(side: &Ex) -> bool {
    side.to_tree() == ExprTree::NaN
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
