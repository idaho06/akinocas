//! The adaptive sampler of parametric curves `(x(t), y(t))` (implementation-plan P7.6;
//! plotting.md §4).

use crate::{Compiled, Polyline, View, adaptive};

/// Samples the curve `(x(t), y(t))`, each coordinate compiled over the one parameter, for `t`
/// across `range` (`range.0 < range.1`), for a pane of `px` pixels showing `view`. Points are
/// exactly `[x(t), y(t)]`, in increasing `t`; the curve is cut where a coordinate is not finite
/// and at poles of either coordinate. The number of points is bounded.
pub fn sample_parametric(
    x: &Compiled,
    y: &Compiled,
    range: (f64, f64),
    view: &View,
    px: (u32, u32),
) -> Vec<Polyline> {
    adaptive::sample_curve(&|t| [x.eval(&[t]), y.eval(&[t])], range, view, px)
}
