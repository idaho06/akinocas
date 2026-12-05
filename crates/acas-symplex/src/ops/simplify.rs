//! Simplify (implementation-plan P2.5, P4.1b; S1 §3, S6 §1).

use crate::context::{declare, new_context, to_radians};
use crate::{from_tree, present, to_tree};
use acas_engine::{
    Branch, Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, LogMode, OpKind,
    SimplifyOptions, TrigMode,
};
use acas_expr::Expr;

/// What Simplify can do for now: the operation itself, with the default options only
/// (Auto, Auto, Principal).
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![
        Capability::Op(OpKind::Simplify),
        Capability::Trig(TrigMode::Auto),
        Capability::Log(LogMode::Auto),
        Capability::Branch(Branch::Principal),
    ]
}

/// Simplifies one expression. Options other than the default are refused (the engine's
/// capabilities list only them). A relation is simplified side by side and keeps the head the
/// user typed (S6 §1).
pub(crate) fn run(
    expr: &Expr,
    options: &SimplifyOptions,
    settings: &EvalSettings,
) -> EngineResponse {
    if options != &SimplifyOptions::default() {
        return Err(EngineError::Unsupported(format!(
            "simplify options {options:?}"
        )));
    }
    let walked = walk(expr, settings)?;
    let result = super::per_side(&walked, |e| simplify_one(e, settings))?;
    Ok(EngineOutput {
        results: vec![result],
        note: None,
    })
}

/// Walks `expr` bottom-up (children first), running the calculus and then the matrix pass on
/// every node.
fn walk(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let expr = match expr {
        Expr::Node(head, children) => Expr::Node(
            head.clone(),
            children
                .iter()
                .map(|child| walk(child, settings))
                .collect::<Result<Vec<_>, EngineError>>()?,
        ),
        leaf => leaf.clone(),
    };
    let expr = super::calculus::eval(expr, settings)?;
    super::matrix::eval(expr, settings)
}

/// Simplifies one non-relation expression in a fresh symplex context (see [`new_context`]):
/// the free variables are declared and trig arguments are converted from degrees (P4.8), then
/// convert, simplify, convert back, present. The time limit is enforced by the worker process.
fn simplify_one(expr: &Expr, settings: &EvalSettings) -> Result<Expr, EngineError> {
    let ctx = new_context(settings);
    declare(&ctx, expr, settings)?;
    let radians = to_radians(expr, settings);
    let tree = to_tree(&radians)?;
    let simplified = ctx.from_tree(&tree).simplify().to_tree();
    let expr = from_tree(&simplified)?;
    Ok(present(expr))
}
