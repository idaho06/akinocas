//! `acas-plot`: plotting without egui (ADR 0028, plotting.md). An f64 evaluator over the AST,
//! the kinds of curve that can be plotted, and samplers that turn a curve into polylines in data
//! coordinates.

mod adaptive;
mod classify;
mod error;
mod eval;
mod explicit;
mod implicit;
mod parametric;
mod view;

pub use classify::{CurveKind, classify};
pub use error::PlotError;
pub use eval::{Angle, Compiled, compile};
pub use explicit::sample_explicit;
pub use implicit::sample_implicit;
pub use parametric::sample_parametric;
pub use view::{Polyline, View};
