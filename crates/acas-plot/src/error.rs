//! Why an expression cannot be plotted.

use thiserror::Error;

/// Why an expression cannot be plotted (ADR 0028 §6). The message completes
/// `Plot: …` on the status line.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlotError {
    /// A function, constant or node the f64 evaluator cannot compute: `cannot plot erf`.
    #[error("cannot plot {0}")]
    Unsupported(String),
    /// A free variable that is not one of the plot's variables: `cannot plot: a is not a plot
    /// variable`.
    #[error("cannot plot: {0} is not a plot variable")]
    FreeVariable(String),
    /// A constant expression whose value is not finite: `not a finite constant`.
    #[error("not a finite constant")]
    NotFinite,
}

impl PlotError {
    /// `cannot plot {what}`.
    pub fn unsupported(what: &str) -> PlotError {
        PlotError::Unsupported(what.to_string())
    }
}
