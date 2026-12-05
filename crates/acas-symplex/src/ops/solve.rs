//! Solve (implementation-plan P4.15; ADR 0024: one entry per solution; derive-reference §2a,
//! §2b check 4, §7).

use acas_engine::{Capability, EngineError, EngineOutput, EngineResponse, EvalSettings, OpKind};
use acas_expr::build::{node, sym};
use acas_expr::{Expr, Head, Name};
use symplex::errors::SymplexError;

use crate::context::{declare_except, free_names, new_context, to_ex};
use crate::{from_tree, present};

/// What this operation adds to the engine's capabilities: the operation itself.
pub(crate) fn capabilities() -> Vec<Capability> {
    vec![Capability::Op(OpKind::Solve)]
}

/// Solves `expr` for the unknown — the one name of `vars`, else the only free variable when
/// `vars` is empty; anything else needs a choice. An `Eq` relation `l = r` is solved as
/// `l - r = 0`, a non-relation expression as `e = 0`. The unknown is declared complex in either
/// domain (derive-reference §2b check 4), so its complex roots are found in the real domain
/// too. Inequalities and `≠` are refused, and so is a vector input (systems are P4.15b). Every
/// root gives one `unknown = root` result, in symplex's order; no solution gives an empty
/// result with a note.
pub(crate) fn run(expr: &Expr, vars: &[Name], settings: &EvalSettings) -> EngineResponse {
    let unknown = unknown_of(expr, vars)?;
    let sides = equation_sides(expr)?;
    let ctx = new_context(settings);
    declare_except(&ctx, expr, settings, &[unknown])?;
    let equation = match sides {
        Some((lhs, rhs)) => to_ex(&ctx, lhs, settings)? - to_ex(&ctx, rhs, settings)?,
        None => to_ex(&ctx, expr, settings)?,
    };
    let var = ctx.symbol(unknown);
    let roots = match equation.solve(&var) {
        Ok(roots) => roots,
        Err(SymplexError::NoSolution { .. }) => Vec::new(),
        Err(e) => return Err(EngineError::Math(e.to_string())),
    };
    if roots.is_empty() {
        return Ok(EngineOutput {
            results: Vec::new(),
            note: Some("No solutions found".into()),
        });
    }
    let results = roots
        .iter()
        .map(|root| {
            Ok(node(
                Head::Eq,
                vec![sym(unknown), present(from_tree(&root.to_tree())?)],
            ))
        })
        .collect::<Result<Vec<_>, EngineError>>()?;
    Ok(EngineOutput {
        results,
        note: None,
    })
}

/// The variable to solve for: the one name of `vars`, else the expression's only free variable
/// when `vars` is empty; anything else (several names, or none free) needs a choice.
fn unknown_of<'a>(expr: &'a Expr, vars: &'a [Name]) -> Result<&'a str, EngineError> {
    match vars {
        [name] => Ok(name.as_str()),
        [] => {
            let free = free_names(expr);
            match free.iter().next() {
                Some(name) if free.len() == 1 => Ok(name),
                _ => Err(EngineError::Unsupported("choose a variable".into())),
            }
        }
        _ => Err(EngineError::Unsupported("choose a variable".into())),
    }
}

/// The sides of the equation to solve: `Some((l, r))` for an `Eq` relation, solved as `l - r`;
/// `None` for a non-relation expression, solved as `e = 0`. An inequality or `≠` is refused,
/// and so is a vector input (systems are a later step).
fn equation_sides(expr: &Expr) -> Result<Option<(&Expr, &Expr)>, EngineError> {
    match expr {
        Expr::Node(Head::Vector, _) => Err(EngineError::Unsupported(
            "solving systems is not available yet".into(),
        )),
        Expr::Node(head, children) if *head == Head::Eq => match children.as_slice() {
            [lhs, rhs] => Ok(Some((lhs, rhs))),
            _ => Ok(None),
        },
        Expr::Node(head, _) if head.is_relation() => Err(EngineError::Unsupported(
            "solving inequalities is not available yet".into(),
        )),
        _ => Ok(None),
    }
}
