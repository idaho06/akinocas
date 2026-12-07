//! The adaptive sampler of explicit curves `y = f(x)` (implementation-plan P7.5; plotting.md §4).

use crate::{Compiled, Polyline, View, adaptive};

/// Samples `f` (compiled over one variable) across the view's horizontal range for a pane of
/// `px` pixels (width, height). Each point is `[x, f(x)]` exactly; the curve is cut where `f` is
/// not finite and at poles, so no false vertical line joins two branches. The number of points
/// is bounded whatever `f` is.
pub fn sample_explicit(f: &Compiled, view: &View, px: (u32, u32)) -> Vec<Polyline> {
    adaptive::sample_curve(&|x| [x, f.eval(&[x])], view.x, view, px)
}
