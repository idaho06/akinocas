//! Check: decides whether a relation holds. The verdict is `true`, `false`, or the
//! relation echoed unchanged with a note
//! — "depends on …" when it fails at some value of its variables, "could not decide" otherwise.

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::sym;
use acas_expr::names::ANGLE_FUNCTIONS;
use acas_expr::{Expr, Head};
use symplex::eq::Equation;
use symplex::tree::ExprTree;

use super::any_node;
use crate::context::{declared_context, free_names, has_free_variable, to_ex};

/// What Check can do: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Check)]
}

/// Decides the relation `expr`: `=`, `≠` between numbers, and inequalities between
/// numbers are decided; anything else is echoed with a note. Anything that is not a relation is
/// refused.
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
        Head::Eq => check_eq(expr, lhs, rhs, &ctx, settings),
        Head::Ne => check_ne(expr, lhs, rhs, &ctx, settings),
        Head::Lt | Head::Le | Head::Gt | Head::Ge => check_order(expr, &ctx, settings),
        // Unreachable after the `is_relation` check above, but the match must stay exhaustive.
        _ => Err(not_a_relation()),
    }
}

/// The refusal for an input that is not a relation.
fn not_a_relation() -> EngineError {
    EngineError::Unsupported("Check needs a relation".into())
}

/// `=`: `Ex::equals` and `Equation::is_identity` on the two sides decide; an identity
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
    let equal = lhs_ex.equals(&rhs_ex);
    let identity = Equation::new(lhs_ex, rhs_ex).is_identity();
    if equal == Some(true) || identity == Some(true) {
        verdict(true)
    } else if equal == Some(false) {
        verdict(false)
    } else if identity == Some(false) {
        echo(expr, &depends_note(expr))
    } else if expands_to_zero(expr, lhs, rhs, ctx, settings)? {
        verdict(true)
    } else {
        echo(expr, "could not decide")
    }
}

/// Whether `lhs - rhs` of the trigonometric relation `expr` is `0` once its angle functions are
/// expanded (see [`super::trig::expand`]). Symplex's equality test leaves open identities such
/// as `sin(4x) = (4 sin(x) - 8 sin(x)^3) cos(x)`. Only a proof of equality counts: a difference
/// that stays says nothing.
fn expands_to_zero(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> Result<bool, EngineError> {
    let has_angle_function = any_node(expr, &|node| {
        matches!(node, Expr::Node(Head::Fn(name), _)
            if ANGLE_FUNCTIONS.contains(&name.as_str()))
    });
    if !has_angle_function {
        return Ok(false);
    }
    let difference = to_ex(ctx, lhs, settings)? - to_ex(ctx, rhs, settings)?;
    let expanded = super::trig::expand(ctx, &difference).expand();
    Ok(expanded.equals(&ctx.int(0)) == Some(true))
}

/// `≠`: decided from the equality of the two sides, and only between numbers — with a
/// free variable the relation is echoed with "could not decide".
fn check_ne(
    expr: &Expr,
    lhs: &Expr,
    rhs: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
    if has_free_variable(expr) {
        return echo(expr, "could not decide");
    }
    let lhs_ex = to_ex(ctx, lhs, settings)?;
    let rhs_ex = to_ex(ctx, rhs, settings)?;
    match lhs_ex.equals(&rhs_ex) {
        Some(true) => verdict(false),
        Some(false) => verdict(true),
        None => echo(expr, "could not decide"),
    }
}

/// `<`, `≤`, `>`, `≥`: only between numbers, where the whole relation is converted and
/// simplified — symplex's boolean `True`/`False` is the verdict. Otherwise the relation is echoed
/// with "could not decide".
fn check_order(
    expr: &Expr,
    ctx: &symplex::context::Context,
    settings: &EvalSettings,
) -> EngineResponse {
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

/// The relation echoed unchanged, with `note`.
fn echo(expr: &Expr, note: &str) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![expr.clone()],
        note: Some(note.to_owned()),
        warning: None,
    })
}
