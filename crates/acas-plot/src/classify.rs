//! What can be plotted, and how (implementation-plan P7.4; ADR 0028 §5).

use acas_expr::{Expr, Name};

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
    let _ = expr;
    todo!("P7.4")
}
