//! What can be plotted, and how (implementation-plan P7.4; ADR 0028 §5).

use std::collections::BTreeSet;

use acas_expr::build::{add, neg};
use acas_expr::{Expr, Head, Name, free_variables};

use crate::PlotError;

/// The kind of curve an expression plots as, with the expressions to evaluate and their
/// variables.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveKind {
    /// `y = f(var)`, with `var` on the horizontal axis.
    Explicit {
        /// The function of `var`.
        f: Expr,
        /// The horizontal variable.
        var: Name,
    },
    /// `(x(param), y(param))`.
    Parametric {
        /// The horizontal coordinate.
        x: Expr,
        /// The vertical coordinate.
        y: Expr,
        /// The parameter.
        param: Name,
    },
    /// `f(x, y) = 0`.
    Implicit {
        /// The function whose zero set is the curve.
        f: Expr,
        /// The horizontal variable.
        x: Name,
        /// The vertical variable.
        y: Name,
    },
}

/// How `expr` plots, or why it cannot be plotted (ADR 0028 §5).
pub fn classify(expr: &Expr) -> Result<CurveKind, PlotError> {
    if let Expr::Node(head, children) = expr {
        match head {
            Head::Define => return Err(unsupported("a definition")),
            Head::Ne | Head::Lt | Head::Le | Head::Gt | Head::Ge => {
                return Err(unsupported("an inequality"));
            }
            Head::Matrix => return Err(unsupported("a matrix")),
            Head::Vector => return classify_vector(children),
            _ => {}
        }
    }
    let vars = free_variables(expr);
    if vars.len() > 2 {
        return Err(unsupported("three or more variables"));
    }
    if let Expr::Node(Head::Eq, sides) = expr
        && let [u, v] = sides.as_slice()
    {
        return classify_equation(u, v, &vars);
    }
    match vars.len() {
        0 => Ok(CurveKind::Explicit {
            f: expr.clone(),
            var: Name::new("x"),
        }),
        1 => Ok(CurveKind::Explicit {
            f: expr.clone(),
            var: first_variable(&vars),
        }),
        _ => Err(unsupported("a surface")),
    }
}

/// `cannot plot {what}`.
fn unsupported(what: &str) -> PlotError {
    PlotError::Unsupported(what.to_string())
}

/// The first variable of `vars` in name order, or `x` when there is none.
fn first_variable(vars: &BTreeSet<Name>) -> Name {
    match vars.iter().next() {
        Some(name) => name.clone(),
        None => Name::new("x"),
    }
}

/// A vector: a 2-vector in one variable is parametric, in no variable a point, anything else a
/// vector.
fn classify_vector(children: &[Expr]) -> Result<CurveKind, PlotError> {
    if children.len() != 2 {
        return Err(unsupported("a vector"));
    }
    let mut vars = BTreeSet::new();
    for child in children {
        vars.extend(free_variables(child));
    }
    match vars.len() {
        0 => Err(unsupported("a point")),
        1 => Ok(CurveKind::Parametric {
            x: children[0].clone(),
            y: children[1].clone(),
            param: first_variable(&vars),
        }),
        _ => Err(unsupported("a vector")),
    }
}

/// An equation `u = v`: `y = f` on either side is explicit in the remaining variable, anything
/// else is implicit.
fn classify_equation(u: &Expr, v: &Expr, vars: &BTreeSet<Name>) -> Result<CurveKind, PlotError> {
    if let Some(kind) = explicit_for_y(u, v) {
        return Ok(kind);
    }
    if let Some(kind) = explicit_for_y(v, u) {
        return Ok(kind);
    }
    let (x, y) = implicit_axes(vars);
    Ok(CurveKind::Implicit {
        f: add(vec![u.clone(), neg(v.clone())]),
        x,
        y,
    })
}

/// `side` is the lone `y` and `other` does not mention `y`: an explicit curve in the variable
/// of `other` (`x` when `other` has none).
fn explicit_for_y(side: &Expr, other: &Expr) -> Option<CurveKind> {
    let y = Name::new("y");
    if *side == Expr::Sym(y.clone()) && !free_variables(other).contains(&y) {
        let vars = free_variables(other);
        let var = if vars.len() == 1 {
            first_variable(&vars)
        } else {
            Name::new("x")
        };
        Some(CurveKind::Explicit {
            f: other.clone(),
            var,
        })
    } else {
        None
    }
}

/// The horizontal and vertical variables of an implicit curve: `x` when present, else the first
/// variable in name order; the other variable when there are two.
fn implicit_axes(vars: &BTreeSet<Name>) -> (Name, Name) {
    let x = if vars.contains(&Name::new("x")) {
        Name::new("x")
    } else {
        first_variable(vars)
    };
    let y = match vars.len() {
        0 => Name::new("y"),
        1 => {
            if x.as_str() == "y" {
                Name::new("x")
            } else {
                Name::new("y")
            }
        }
        _ => match vars.iter().find(|name| name.as_str() != x.as_str()) {
            Some(name) => name.clone(),
            None => Name::new("y"),
        },
    };
    (x, y)
}
