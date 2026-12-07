//! A classified curve compiled for sampling (implementation-plan P7.8; ADR 0028 §5–6): one
//! [`CompiledCurve`] per [`CurveKind`], compiled with [`compile_curve`] and sampled with
//! [`CompiledCurve::sample`].

use crate::{
    Angle, Compiled, CurveKind, PlotError, Polyline, View, compile, sample_explicit,
    sample_implicit, sample_parametric,
};

/// A [`CurveKind`] compiled for evaluation: each of its expressions over its variables.
#[derive(Debug, Clone)]
pub enum CompiledCurve {
    /// `y = f(var)`, compiled over `[var]`.
    Explicit(Compiled),
    /// `(x(param), y(param))`, both compiled over `[param]`.
    Parametric(Compiled, Compiled),
    /// `f(x, y) = 0`, compiled over `[x, y]`.
    Implicit(Compiled),
}

/// Compiles `kind` in `angle`: an explicit curve compiles its function over its variable, a
/// parametric curve its `x` then its `y` over the parameter, an implicit curve its function
/// over `[x, y]`; the first error wins, in that order.
pub fn compile_curve(kind: &CurveKind, angle: Angle) -> Result<CompiledCurve, PlotError> {
    Ok(match kind {
        CurveKind::Explicit { f, var } => {
            CompiledCurve::Explicit(compile(f, std::slice::from_ref(var), angle)?)
        }
        CurveKind::Parametric { x, y, param } => {
            let vars = std::slice::from_ref(param);
            CompiledCurve::Parametric(compile(x, vars, angle)?, compile(y, vars, angle)?)
        }
        CurveKind::Implicit { f, x, y } => {
            CompiledCurve::Implicit(compile(f, &[x.clone(), y.clone()], angle)?)
        }
    })
}

impl CompiledCurve {
    /// Samples the curve for a pane of `px` pixels (width, height) showing `view`, with `range`
    /// the parameter range of a parametric curve (ignored by the other kinds): the polylines of
    /// [`sample_explicit`], [`sample_parametric`] or [`sample_implicit`].
    pub fn sample(&self, range: (f64, f64), view: &View, px: (u32, u32)) -> Vec<Polyline> {
        match self {
            CompiledCurve::Explicit(f) => sample_explicit(f, view, px),
            CompiledCurve::Parametric(x, y) => sample_parametric(x, y, range, view, px),
            CompiledCurve::Implicit(f) => sample_implicit(f, view, px),
        }
    }
}
