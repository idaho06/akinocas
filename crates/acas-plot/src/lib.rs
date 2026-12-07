//! `acas-plot`: plotting without egui (ADR 0028, plotting.md). An f64 evaluator over the AST,
//! the kinds of curve that can be plotted, and samplers that turn a curve into polylines in data
//! coordinates.

mod error;
mod eval;

pub use error::PlotError;
pub use eval::{Angle, Compiled, compile};
