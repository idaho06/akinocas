//! The samplers of parametric curves `(x(t), y(t))`: the adaptive one across a range, and the
//! discrete one at uniform parameters.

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

/// Samples the curve `(x(t), y(t))` at `count` uniform parameters across `range` (`range.0 <
/// range.1`): the parameters are `t_i = range.0 + (range.1 - range.0) * i / (count - 1)` for
/// `i` in `0..count`, with the last one exactly `range.1` so rounding cannot move it. Each point
/// is exactly `[x(t_i), y(t_i)]`, in increasing `t`; a point with a non-finite coordinate is
/// skipped. Returns one polyline with the remaining points — an empty `Vec` when none remain —
/// whatever the view, which does not filter the points. A `count` below 2 is treated as 2.
pub fn sample_discrete(x: &Compiled, y: &Compiled, range: (f64, f64), count: u32) -> Vec<Polyline> {
    let count = count.max(2);
    let (lo, hi) = range;
    let mut points = Vec::with_capacity(count as usize);
    for i in 0..count {
        let t = if i == count - 1 {
            hi
        } else {
            lo + (hi - lo) * i as f64 / (count - 1) as f64
        };
        let point = [x.eval(&[t]), y.eval(&[t])];
        if point[0].is_finite() && point[1].is_finite() {
            points.push(point);
        }
    }
    if points.is_empty() {
        Vec::new()
    } else {
        vec![points]
    }
}
