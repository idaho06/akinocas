//! `acas-plot`: plotting without egui. An f64 evaluator over the AST (complex values are
//! evaluated inside `re`/`im`/`phase`/`conj`/`abs`; a curve stays real),
//! the kinds of curve that can be plotted, and samplers that turn a curve into polylines in data
//! coordinates.

mod adaptive;
mod classify;
mod complex;
mod curve;
mod error;
mod eval;
mod explicit;
mod implicit;
mod parametric;
pub mod png;
mod region;
pub mod svg;
mod targets;
mod view;

pub use classify::{CurveKind, classify, restrict};
pub use curve::{CompiledCurve, CurveStyle, compile_curve};
pub use error::PlotError;
pub use eval::{Angle, Compiled, compile, eval_const, param_range};
pub use explicit::sample_explicit;
pub use implicit::sample_implicit;
pub use parametric::{sample_discrete, sample_parametric};
pub use region::RegionCondition;
pub use svg::{DOT_RADIUS, PALETTE};
pub use targets::plot_targets;
pub use view::{Polyline, View};
