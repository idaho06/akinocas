//! A classified curve compiled for sampling: one
//! [`CompiledCurve`] per [`CurveKind`], compiled with [`compile_curve`] and sampled with
//! [`CompiledCurve::sample`].

use crate::{
    Angle, Compiled, CurveKind, PlotError, Polyline, View, compile, eval_const, sample_discrete,
    sample_explicit, sample_implicit, sample_parametric,
};

/// A [`CurveKind`] compiled for evaluation: each of its expressions over its variables.
#[derive(Debug, Clone)]
pub enum CompiledCurve {
    /// `y = f(var)`, compiled over `[var]`.
    Explicit(Compiled),
    /// `(x(param), y(param))`, both compiled over `[param]`.
    Parametric(Compiled, Compiled),
    /// `(x(param), y(param))` drawn as `count` dots, both compiled over `[param]`.
    ParametricDots(Compiled, Compiled, u32),
    /// `f(x, y) = 0`, compiled over `[x, y]`.
    Implicit(Compiled),
    /// The constant `(x, y)` pairs of a point set, each coordinate evaluated as a constant.
    Points(Vec<[f64; 2]>),
}

/// How a compiled curve is drawn: as a line, or as dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveStyle {
    /// A stroked polyline.
    Line,
    /// One dot per point.
    Dots,
}

/// Compiles `kind` in `angle`: an explicit curve compiles its function over its variable, a
/// parametric curve its `x` then its `y` over the parameter, an implicit curve its function
/// over `[x, y]`, a point set each pair's coordinates as constants; the first error wins, in
/// that order.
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
        CurveKind::Points { pairs } => {
            let mut points = Vec::with_capacity(pairs.len());
            for [x, y] in pairs {
                points.push([eval_const(x, angle)?, eval_const(y, angle)?]);
            }
            CompiledCurve::Points(points)
        }
    })
}

impl CompiledCurve {
    /// How the curve is drawn: [`CurveStyle::Dots`] for a point set or a discrete parametric
    /// curve, [`CurveStyle::Line`] otherwise.
    pub fn style(&self) -> CurveStyle {
        match self {
            CompiledCurve::Points(_) | CompiledCurve::ParametricDots(..) => CurveStyle::Dots,
            _ => CurveStyle::Line,
        }
    }

    /// Turns a parametric curve into a discrete one drawn as `count` dots across its range;
    /// every other variant is returned unchanged.
    pub fn discrete(self, count: u32) -> CompiledCurve {
        match self {
            CompiledCurve::Parametric(x, y) => CompiledCurve::ParametricDots(x, y, count),
            other => other,
        }
    }

    /// Samples the curve for a pane of `px` pixels (width, height) showing `view`, with `range`
    /// the parameter range of a parametric curve (ignored by the other kinds): the polylines of
    /// [`sample_explicit`], [`sample_parametric`], [`sample_discrete`] or [`sample_implicit`].
    /// A point set or a discrete curve samples to exactly one polyline holding all its points
    /// in order — the view and `range` do not filter them, the renderers clip — so the usual
    /// invariant that every polyline of a line curve has at least two points does not hold for
    /// them.
    pub fn sample(&self, range: (f64, f64), view: &View, px: (u32, u32)) -> Vec<Polyline> {
        match self {
            CompiledCurve::Explicit(f) => sample_explicit(f, view, px),
            CompiledCurve::Parametric(x, y) => sample_parametric(x, y, range, view, px),
            CompiledCurve::ParametricDots(x, y, count) => sample_discrete(x, y, range, *count),
            CompiledCurve::Implicit(f) => sample_implicit(f, view, px),
            CompiledCurve::Points(points) => vec![points.clone()],
        }
    }
}
