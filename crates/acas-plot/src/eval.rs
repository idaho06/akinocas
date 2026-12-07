//! The f64 evaluator (implementation-plan P7.3; plotting.md §3; ADR 0028 §6).

use acas_expr::{Expr, Name};

use crate::PlotError;

/// The angle unit of the trigonometric functions' arguments, as the session's setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Angle {
    /// Arguments in radians.
    #[default]
    Radian,
    /// Arguments in degrees: `sin(90) = 1`.
    Degree,
}

/// An expression compiled for fast evaluation at f64 points.
#[derive(Debug, Clone)]
pub struct Compiled {
    _private: (),
}

/// Compiles `expr` over the variables `vars` (in that order) for [`Compiled::eval`].
pub fn compile(expr: &Expr, vars: &[Name], angle: Angle) -> Result<Compiled, PlotError> {
    let _ = (expr, vars, angle);
    todo!("P7.3")
}

impl Compiled {
    /// The value at `args` (one per variable, in the order given to [`compile`]). Domain errors
    /// give `NaN`.
    pub fn eval(&self, args: &[f64]) -> f64 {
        let _ = args;
        todo!("P7.3")
    }
}
