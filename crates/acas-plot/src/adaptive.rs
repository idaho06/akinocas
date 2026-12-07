//! The generic adaptive sampling core (plotting.md §4): uniform seed samples over a
//! parameter interval, recursive bisection where the curve is not smooth on screen, and a
//! cut wherever the point function is not finite or jumps across the view (a pole, or the
//! boundary of a domain gap). The explicit sampler wraps it with `t -> [t, f(t)]`; the
//! parametric sampler reuses it with its own point function `t -> [x(t), y(t)]`.

use crate::{Polyline, View};

/// The recursion depth limit of the adaptive subdivision.
const MAX_DEPTH: u32 = 12;
/// The longest segment, in pixels, accepted without further subdivision.
const SEGMENT_PX: f64 = 4.0;
/// The largest turning angle at a midpoint, in radians (10°), still smooth.
const ANGLE_RAD: f64 = std::f64::consts::PI / 18.0;
/// The bisection steps toward the boundary of a defined region (a domain gap).
const GAP_STEPS: usize = 30;
/// The bisection steps toward a suspected pole.
const POLE_STEPS: usize = 40;
/// A same-sign jump this many view heights tall is taken for a pole.
const JUMP_FACTOR: f64 = 10.0;
/// The point budget, as a multiple of the pane's width in pixels.
const BUDGET_FACTOR: usize = 20;

/// Samples the curve `point` over the parameter range `t_range` for a pane of `px` pixels
/// (width, height) showing `view`, and returns its polylines of points in data coordinates.
///
/// The seed is a uniform grid of about `px.0 / 2` intervals over `t_range`, both ends
/// included; each interval is then refined by bisection while the curve is not smooth on
/// screen, the depth is under the limit and the budget of `BUDGET_FACTOR * px.0` points is
/// not exhausted. A new polyline starts wherever `point` is not finite (the boundary of
/// the defined region is approached by bisection) and at a pole of either coordinate
/// between two finite points, where the two sides are not joined. Only finite points are
/// kept, every returned polyline has at least two points with strictly increasing parameter,
/// and the total number of points is at most the budget, whatever the curve is.
pub(crate) fn sample_curve(
    point: &dyn Fn(f64) -> [f64; 2],
    t_range: (f64, f64),
    view: &View,
    px: (u32, u32),
) -> Vec<Polyline> {
    let (t0, t1) = t_range;
    let intervals = (px.0 / 2).max(2) as usize;
    let mut s = Sampler {
        point,
        sx: f64::from(px.0) / (view.x.1 - view.x.0),
        sy: f64::from(px.1) / (view.y.1 - view.y.0),
        view: *view,
        budget: BUDGET_FACTOR * px.0 as usize,
        used: 0,
        lines: Vec::new(),
        cur: Vec::new(),
        cur_t: f64::NEG_INFINITY,
    };
    let mut prev: Option<(f64, [f64; 2])> = None;
    for i in 0..=intervals {
        let t = grid_point(t0, t1, i, intervals);
        let p = point(t);
        match (prev, finite(p)) {
            // Both seed points finite: refine the interval between them.
            (Some((pt, pp)), true) if finite(pp) => s.interval(pt, pp, t, p, 0, true),
            // The curve leaves the defined region: end the polyline at the gap's boundary.
            (Some((pt, pp)), false) if finite(pp) => {
                let end = s.approach_gap((pt, pp), t);
                s.push(end.0, end.1);
                s.close_line();
            }
            // The curve re-enters the defined region: restart a polyline at the boundary.
            (Some((pt, _)), true) => {
                let start = s.approach_gap((t, p), pt);
                s.restart(start, t, p, 0, true);
            }
            // The first seed point opens the first polyline.
            (None, true) => s.begin(t, p),
            // Still outside the defined region.
            _ => {}
        }
        prev = Some((t, p));
    }
    s.close_line();
    s.lines
}

/// The `i`-th of the `n + 1` uniform parameters over `[t0, t1]`, with both ends exact.
fn grid_point(t0: f64, t1: f64, i: usize, n: usize) -> f64 {
    if i == 0 {
        t0
    } else if i == n {
        t1
    } else {
        t0 + (t1 - t0) * (i as f64) / (n as f64)
    }
}

/// Whether both coordinates of `p` are finite.
fn finite(p: [f64; 2]) -> bool {
    p[0].is_finite() && p[1].is_finite()
}

/// Whether all three points lie strictly outside the view on the same side of either axis,
/// so the segment between them is far off-screen and needs no refinement.
fn off_screen(view: &View, a: [f64; 2], m: [f64; 2], b: [f64; 2]) -> bool {
    let ranges = [view.x, view.y];
    (0..2).any(|i| {
        let (lo, hi) = ranges[i];
        (a[i] < lo && m[i] < lo && b[i] < lo) || (a[i] > hi && m[i] > hi && b[i] > hi)
    })
}

/// Whether the jump in one coordinate from `a` to `b` looks like a pole rather than a steep
/// part of the curve: it crosses the whole `range` of that axis with a sign change, or it is
/// much longer than the range.
fn jump_is_pole(a: f64, b: f64, range: (f64, f64)) -> bool {
    let lo = a.min(b);
    let hi = a.max(b);
    let sign_change = (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0);
    let len = range.1 - range.0;
    (sign_change && lo < range.0 && hi > range.1) || hi - lo > JUMP_FACTOR * len
}

/// The sampler's state: the point function, the pixel scales, the point budget and the
/// polylines built so far.
struct Sampler<'a> {
    /// The curve as a point function of the parameter.
    point: &'a dyn Fn(f64) -> [f64; 2],
    /// Pixels per data unit horizontally.
    sx: f64,
    /// Pixels per data unit vertically.
    sy: f64,
    /// The view, for the off-screen and jump tests on both coordinates.
    view: View,
    /// The total number of points allowed.
    budget: usize,
    /// The number of points used so far.
    used: usize,
    /// The finished polylines.
    lines: Vec<Polyline>,
    /// The polyline being built.
    cur: Polyline,
    /// The parameter of the last point of `cur`.
    cur_t: f64,
}

impl Sampler<'_> {
    /// Appends the point `p` at parameter `t` to the current polyline, when it is finite,
    /// within the budget and strictly after the previous point.
    fn push(&mut self, t: f64, p: [f64; 2]) {
        if !finite(p) || self.used >= self.budget {
            return;
        }
        if !self.cur.is_empty() && t <= self.cur_t {
            return;
        }
        self.cur.push(p);
        self.cur_t = t;
        self.used += 1;
    }

    /// Starts a new polyline at the point `(t, p)`.
    fn begin(&mut self, t: f64, p: [f64; 2]) {
        self.cur.clear();
        self.cur_t = f64::NEG_INFINITY;
        self.push(t, p);
    }

    /// Closes the current polyline, keeping it when it has at least two points.
    fn close_line(&mut self) {
        if self.cur.len() >= 2 {
            self.lines.push(std::mem::take(&mut self.cur));
        } else {
            self.cur.clear();
        }
        self.cur_t = f64::NEG_INFINITY;
    }

    /// The point of the curve at parameter `t`.
    fn at(&self, t: f64) -> [f64; 2] {
        (self.point)(t)
    }

    /// Starts a new polyline at `start` and refines from it toward `(b, pb)`.
    fn restart(
        &mut self,
        start: (f64, [f64; 2]),
        b: f64,
        pb: [f64; 2],
        depth: u32,
        allow_cut: bool,
    ) {
        self.begin(start.0, start.1);
        if start.0 < b {
            self.interval(start.0, start.1, b, pb, depth, allow_cut);
        } else {
            self.push(b, pb);
        }
    }

    /// Cuts the current polyline between the boundary points `left` and `right`: it ends at
    /// `left`, and a new polyline starts at `right` and refines toward `(b, pb)`.
    fn cut(
        &mut self,
        left: (f64, [f64; 2]),
        right: (f64, [f64; 2]),
        b: f64,
        pb: [f64; 2],
        depth: u32,
    ) {
        self.push(left.0, left.1);
        self.close_line();
        self.restart(right, b, pb, depth, false);
    }

    /// Refines the interval `[a, b]`, whose ends are finite and in the current polyline,
    /// appending its points and cutting where the curve is not finite or has a pole.
    /// `allow_cut` is false right after a cut, so a cut is never re-detected at its own
    /// edge.
    fn interval(
        &mut self,
        a: f64,
        pa: [f64; 2],
        b: f64,
        pb: [f64; 2],
        depth: u32,
        allow_cut: bool,
    ) {
        let m = 0.5 * (a + b);
        if !(m > a && m < b) {
            self.push(b, pb);
            return;
        }
        let pm = self.at(m);
        if !finite(pm) {
            self.cut_at_gap(a, pa, m, b, pb, depth);
            return;
        }
        if off_screen(&self.view, pa, pm, pb) {
            self.push(b, pb);
            return;
        }
        if allow_cut && let Some(axis) = self.pole_suspected(pa, pb) {
            self.cut_at_pole(a, pa, b, pb, axis, depth);
            return;
        }
        if depth >= MAX_DEPTH || self.used >= self.budget || self.smooth(pa, pm, pb) {
            self.push(b, pb);
            return;
        }
        self.interval(a, pa, m, pm, depth + 1, allow_cut);
        self.interval(m, pm, b, pb, depth + 1, allow_cut);
    }

    /// Cuts at the gap around the non-finite point `m` inside `[a, b]`: approaches the
    /// boundaries of the defined region on both sides by bisection and starts a new
    /// polyline after the gap.
    fn cut_at_gap(&mut self, a: f64, pa: [f64; 2], m: f64, b: f64, pb: [f64; 2], depth: u32) {
        let left = self.approach_gap((a, pa), m);
        let right = self.approach_gap((b, pb), m);
        self.cut(left, right, b, pb, depth);
    }

    /// Cuts at a suspected pole inside `[a, b]`: bisects on the coordinate `axis` that
    /// jumped, toward the point of unbounded growth, and does not join the two sides of it.
    fn cut_at_pole(&mut self, a: f64, pa: [f64; 2], b: f64, pb: [f64; 2], axis: usize, depth: u32) {
        let mut lo = a;
        let mut plo = pa;
        let mut hi = b;
        let mut phi = pb;
        let mut gap_at = None;
        for _ in 0..POLE_STEPS {
            let m = 0.5 * (lo + hi);
            if !(m > lo && m < hi) {
                break;
            }
            let pm = self.at(m);
            if !finite(pm) {
                gap_at = Some(m);
                break;
            }
            if pm[axis].is_sign_negative() != plo[axis].is_sign_negative() {
                hi = m;
                phi = pm;
            } else if pm[axis].is_sign_negative() != phi[axis].is_sign_negative()
                || pm[axis].abs() > plo[axis].abs()
            {
                lo = m;
                plo = pm;
            } else {
                hi = m;
                phi = pm;
            }
        }
        let (left, right) = match gap_at {
            Some(m) => (
                self.approach_gap((lo, plo), m),
                self.approach_gap((hi, phi), m),
            ),
            None => ((lo, plo), (hi, phi)),
        };
        self.cut(left, right, b, pb, depth);
    }

    /// Bisects between the finite point `defined` and the non-finite parameter `undefined`
    /// toward the boundary of the defined region; returns the finite point nearest it.
    fn approach_gap(&self, mut defined: (f64, [f64; 2]), mut undefined: f64) -> (f64, [f64; 2]) {
        for _ in 0..GAP_STEPS {
            let m = 0.5 * (defined.0 + undefined);
            if !(m > defined.0.min(undefined) && m < defined.0.max(undefined)) {
                break;
            }
            let pm = self.at(m);
            if finite(pm) {
                defined = (m, pm);
            } else {
                undefined = m;
            }
        }
        defined
    }

    /// The coordinate whose jump from `pa` to `pb` looks like a pole rather than a steep
    /// part of the curve, if any: a jump that crosses the whole view on that axis with a
    /// sign change, or that is much longer than the view on that axis.
    fn pole_suspected(&self, pa: [f64; 2], pb: [f64; 2]) -> Option<usize> {
        let ranges = [self.view.x, self.view.y];
        (0..2).find(|&i| jump_is_pole(pa[i], pb[i], ranges[i]))
    }

    /// Whether `[pa, pm, pb]` is smooth on screen: the chord is at most `SEGMENT_PX` long
    /// and the turning angle at the midpoint at most `ANGLE_RAD`, in pixels.
    fn smooth(&self, pa: [f64; 2], pm: [f64; 2], pb: [f64; 2]) -> bool {
        let chord = ((pb[0] - pa[0]) * self.sx).hypot((pb[1] - pa[1]) * self.sy);
        if chord > SEGMENT_PX {
            return false;
        }
        let ux = (pm[0] - pa[0]) * self.sx;
        let uy = (pm[1] - pa[1]) * self.sy;
        let vx = (pb[0] - pm[0]) * self.sx;
        let vy = (pb[1] - pm[1]) * self.sy;
        (ux * vy - uy * vx).abs().atan2(ux * vx + uy * vy) <= ANGLE_RAD
    }
}
