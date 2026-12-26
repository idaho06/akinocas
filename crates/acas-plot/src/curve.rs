//! A classified curve compiled for sampling: one [`CompiledCurve`] per [`CurveKind`], compiled
//! with [`compile_curve`], sampled with [`CompiledCurve::sample`], and a region filled with
//! [`CompiledCurve::fill`].

use acas_expr::build;

use crate::classify::wrap_domain;
use crate::implicit::clip_to_domain;
use crate::region::{self, RegionCondition};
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
    /// `f(x, y) = 0`: the function compiled over `[x, y]` and, when the curve is restricted, the
    /// domain compiled over `[x, y]` — the constant 1 wrapped in the domain's `piecewise` calls,
    /// finite inside the domain and NaN outside. `None` when the domain is empty, so an
    /// unrestricted curve does no extra work.
    Implicit(Compiled, Option<Compiled>),
    /// A region: its conditions compiled over `[x, y]`, each with its margin, its strictness and
    /// the other conditions as a domain.
    Region(Vec<RegionCondition>),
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
/// parametric curve its `x` then its `y` over the parameter, an implicit curve its function over
/// `[x, y]` and, when restricted, its domain over `[x, y]`, a region each condition's margin over
/// `[x, y]` with the other conditions as a domain, a point set each pair's coordinates as
/// constants; the first error wins, in that order.
pub fn compile_curve(kind: &CurveKind, angle: Angle) -> Result<CompiledCurve, PlotError> {
    Ok(match kind {
        CurveKind::Explicit { f, var } => {
            CompiledCurve::Explicit(compile(f, std::slice::from_ref(var), angle)?)
        }
        CurveKind::Parametric { x, y, param } => {
            let vars = std::slice::from_ref(param);
            CompiledCurve::Parametric(compile(x, vars, angle)?, compile(y, vars, angle)?)
        }
        CurveKind::Implicit { f, x, y, domain } => {
            let vars = [x.clone(), y.clone()];
            let f = compile(f, &vars, angle)?;
            let domain = if domain.is_empty() {
                None
            } else {
                Some(compile(&wrap_domain(build::int(1), domain), &vars, angle)?)
            };
            CompiledCurve::Implicit(f, domain)
        }
        CurveKind::Region { conds, x, y } => {
            let vars = [x.clone(), y.clone()];
            CompiledCurve::Region(region::compile_conditions(conds, &vars, angle)?)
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
    /// [`sample_explicit`], [`sample_parametric`], [`sample_discrete`] or [`sample_implicit`],
    /// an implicit curve's clipped to its domain when it has one. A region samples to the
    /// boundaries of its non-strict conditions, each drawn only where the other conditions hold.
    /// A point set or a discrete curve samples to exactly one polyline holding all its points in
    /// order — the view and `range` do not filter them, the renderers clip — so the usual
    /// invariant that every polyline of a line curve has at least two points does not hold for
    /// them.
    pub fn sample(&self, range: (f64, f64), view: &View, px: (u32, u32)) -> Vec<Polyline> {
        match self {
            CompiledCurve::Explicit(f) => sample_explicit(f, view, px),
            CompiledCurve::Parametric(x, y) => sample_parametric(x, y, range, view, px),
            CompiledCurve::ParametricDots(x, y, count) => sample_discrete(x, y, range, *count),
            CompiledCurve::Implicit(f, domain) => {
                let lines = sample_implicit(f, view, px);
                match domain {
                    Some(domain) => clip_to_domain(lines, domain),
                    None => lines,
                }
            }
            CompiledCurve::Region(conditions) => region::boundaries(conditions, false, view, px),
            CompiledCurve::Points(points) => vec![points.clone()],
        }
    }

    /// The filled polygons of a region for a pane of `px` pixels showing `view`: the convex
    /// polygons covering where every condition holds. Any other curve fills nothing.
    pub fn fill(&self, view: &View, px: (u32, u32)) -> Vec<Polyline> {
        match self {
            CompiledCurve::Region(conditions) => region::fill(conditions, view, px),
            _ => Vec::new(),
        }
    }

    /// The dashed boundaries of a region for a pane of `px` pixels showing `view`: the zero sets
    /// of its strict conditions, each drawn only where the other conditions hold. Any other
    /// curve has no dashes.
    pub fn dashed(&self, view: &View, px: (u32, u32)) -> Vec<Polyline> {
        match self {
            CompiledCurve::Region(conditions) => region::boundaries(conditions, true, view, px),
            _ => Vec::new(),
        }
    }
}
