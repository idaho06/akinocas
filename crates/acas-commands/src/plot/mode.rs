//! Plot mode: the cross keys, the pane's mouse actions, zoom, centre, reset, trace and the
//! current curve.

use acas_plot::{Compiled, CompiledCurve};
use acas_session::PlotView;

use crate::effect::Effect;
use crate::localize;
use crate::spec::Mode;
use crate::state::AppState;

use super::{angle, compile_session_curve, enter_plot};

/// One arrow direction of the cross keys (`plot.cross_*`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Dir {
    /// `←`: one pixel left (ten with `Shift`).
    Left,
    /// `→`: one pixel right (ten with `Shift`).
    Right,
    /// `↑`: one pixel up — the next curve while tracing.
    Up,
    /// `↓`: one pixel down — the previous curve while tracing.
    Down,
}

/// The axes a zoom key (`plot.zoom_*`) acts on.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Axes {
    /// Both ranges (`plot.zoom_in`/`plot.zoom_out`).
    Both,
    /// The horizontal one (`plot.zoom_in_x`/`plot.zoom_out_x`).
    X,
    /// The vertical one (`plot.zoom_in_y`/`plot.zoom_out_y`).
    Y,
}

/// `Action::PlotResized`: the pane was drawn at this size in pixels; an arrow moves the cross
/// one pixel of it. A zero size counts as one pixel, so a pixel step never divides by zero.
pub(crate) fn resized(state: &mut AppState, width: u32, height: u32) {
    state.plot.pane = (width.max(1), height.max(1));
}

/// `Action::PlotPan`: a drag moved the view by `(dx, dy)` in data units — added to both ends of
/// both ranges. Not undoable, and the message is kept. A pan that would make the view unusable
/// is not stored.
pub(crate) fn pan(state: &mut AppState, dx: f64, dy: f64) {
    set_view(state, |view| {
        view.x.0 += dx;
        view.x.1 += dx;
        view.y.0 += dy;
        view.y.1 += dy;
    });
}

/// `Action::PlotZoomAt`: a wheel step scaled both ranges by `factor` around the point `(x, y)`,
/// which stays where it is. Not undoable, and the message is kept. A zoom that would make the
/// view unusable is not stored.
pub(crate) fn zoom_at(state: &mut AppState, x: f64, y: f64, factor: f64) {
    set_view(state, |view| {
        view.x = scale_at(view.x, x, factor);
        view.y = scale_at(view.y, y, factor);
    });
}

/// `Action::PlotSetCross`: a click placed the cross at `(x, y)` and the app entered Plot
/// mode, stopping a playing demo first (see [`enter_plot`]). While tracing only x is taken
/// and y follows the curve (see [`follow_y`]). Not undoable, and the message is kept. A click
/// with a non-finite coordinate is ignored: nothing changes, not even the mode. Returns the
/// demo stop's effects.
pub(crate) fn set_cross(state: &mut AppState, x: f64, y: f64) -> Vec<Effect> {
    // A non-finite click changes nothing, not even the mode.
    if !x.is_finite() || !y.is_finite() {
        return Vec::new();
    }
    // An overlay (a form, the menu, the palette) or the author line takes the click: it changes
    // nothing there.
    if state.mode.is_overlay() || state.mode == Mode::Author {
        return Vec::new();
    }
    clamp_current(state);
    state.plot.cross[0] = x;
    if state.plot.trace {
        follow_y(state);
    } else {
        state.plot.cross[1] = y;
    }
    enter_plot(state)
}

/// A cross arrow (`plot.cross_*`): `pixels` pixels of the pane — one, ten with `Shift`. Not
/// tracing, the arrow moves the cross in its direction, up adding to y; a non-finite new
/// coordinate leaves the cross unchanged. Tracing, `←`/`→` move along the current curve
/// ([`step_along`]) and `↑`/`↓` switch the traced curve ([`switch_curve`]).
pub(crate) fn move_cross(state: &mut AppState, dir: Dir, pixels: u32) {
    clamp_current(state);
    if state.plot.trace {
        match dir {
            Dir::Left => step_along(state, -(pixels as f64)),
            Dir::Right => step_along(state, pixels as f64),
            Dir::Up => switch_curve(state, -1),
            Dir::Down => switch_curve(state, 1),
        }
        return;
    }
    let (px, py) = pixel(state);
    let step = pixels as f64;
    match dir {
        Dir::Left => set_cross_finite(state, 0, state.plot.cross[0] - step * px),
        Dir::Right => set_cross_finite(state, 0, state.plot.cross[0] + step * px),
        Dir::Up => set_cross_finite(state, 1, state.plot.cross[1] + step * py),
        Dir::Down => set_cross_finite(state, 1, state.plot.cross[1] - step * py),
    }
}

/// A zoom key (`plot.zoom_*`): the ranges of `axes` scale by `factor` — ½ in, 2 out — around
/// the view's centre, not the cross. Through [`set_view`], so not undoable and the options are
/// kept; a zoom that would make the view unusable is not stored.
pub(crate) fn zoom(state: &mut AppState, axes: Axes, factor: f64) {
    set_view(state, |view| {
        if matches!(axes, Axes::Both | Axes::X) {
            view.x = scale_around_centre(view.x, factor);
        }
        if matches!(axes, Axes::Both | Axes::Y) {
            view.y = scale_around_centre(view.y, factor);
        }
    });
}

/// `plot.center` (C): the same range sizes, centred on the cross. A centre that would make the
/// view unusable is not stored.
pub(crate) fn center(state: &mut AppState) {
    let [cx, cy] = state.plot.cross;
    set_view(state, |view| {
        view.x = centre_on(view.x, cx);
        view.y = centre_on(view.y, cy);
    });
}

/// `plot.reset` (R): the default ranges (−5..5 on both axes), keeping the aspect lock and the
/// grid.
pub(crate) fn reset(state: &mut AppState) {
    let default = PlotView::default();
    set_view(state, |view| {
        view.x = default.x;
        view.y = default.y;
    });
}

/// `plot.trace` (F3/T): toggles tracing the current curve. Off, it ends the trace;
/// on with no curves, the error `Trace: no curves`; on an implicit curve or a region, the error
/// `Trace: not for implicit curves`, on a point set `Trace: not for point sets` and on a discrete
/// curve `Trace: not for discrete curves`, and no trace; on an explicit one, the cross's y
/// becomes f(cross x); on a parametric one, the parameter starts at the middle of the curve's
/// range and the cross becomes (x(t), y(t)).
pub(crate) fn trace(state: &mut AppState) {
    if state.plot.trace {
        state.plot.trace = false;
        return;
    }
    if state.session.curves().is_empty() {
        state.error(state.tr("msg-trace-no-curves", "Trace: no curves"));
        return;
    }
    clamp_current(state);
    match traced(state) {
        Err(error) => {
            state.error(state.trf(
                "msg-trace-failed",
                &[("error", &error)],
                &format!("Trace: {error}"),
            ));
        }
        Ok(CompiledCurve::Implicit(..) | CompiledCurve::Region(..)) => {
            state.error(state.tr("msg-trace-implicit", "Trace: not for implicit curves"))
        }
        Ok(CompiledCurve::Points(_)) => {
            state.error(state.tr("msg-trace-points", "Trace: not for point sets"))
        }
        Ok(CompiledCurve::ParametricDots(..)) => {
            state.error(state.tr("msg-trace-discrete", "Trace: not for discrete curves"))
        }
        Ok(CompiledCurve::Explicit(f)) => {
            state.plot.trace = true;
            follow_explicit(state, &f);
        }
        Ok(CompiledCurve::Parametric(x, y)) => {
            state.plot.trace = true;
            trace_parametric(state, &x, &y);
        }
    }
}

/// `plot.next_curve` (Tab): the next curve becomes the current one, with wrap.
pub(crate) fn next_curve(state: &mut AppState) {
    let len = state.session.curves().len();
    state.plot.current = if len == 0 {
        0
    } else {
        step_index(state.plot.current, 1, len)
    };
}

/// `plot.delete_curve` (Delete): removes the current curve, undoably, and clamps
/// the current index to the new last curve — 0 when none is left, which also ends the trace.
pub(crate) fn delete_curve(state: &mut AppState) {
    let current = clamp_current(state);
    if state.session.curves().is_empty() {
        return;
    }
    let _ = state.session.remove_curve(current);
    clamp_current(state);
    if state.session.curves().is_empty() {
        state.plot.trace = false;
    }
}

// ---------------------------------------------------------------- the helpers

/// Replaces the session's plot view with the current one changed by `change`, through
/// [`store_view`]: not undoable, and the options (aspect lock, grid) are kept.
/// Returns whether the changed view was stored.
pub(crate) fn set_view(state: &mut AppState, change: impl FnOnce(&mut PlotView)) -> bool {
    let mut view = *state.session.plot_view();
    change(&mut view);
    store_view(state, view)
}

/// Stores `view` as the session's plot view when it can be drawn and moved — usable
/// ([`PlotView::is_usable`]) with a span of at least `1e-12` on each axis ([`drawable_span`]) —
/// and keeps the old view otherwise. Not undoable. Returns whether
/// `view` was stored.
pub(crate) fn store_view(state: &mut AppState, view: PlotView) -> bool {
    let stored = view.is_usable() && drawable_span(view.x) && drawable_span(view.y);
    if stored {
        state.session.set_plot_view(view);
    }
    stored
}

/// Whether one axis of a changed view is still drawable and movable: the span is
/// finite and at least `1e-12` in absolute terms — together with [`PlotView::is_usable`]'s
/// relative rule (the span at least `1e-12` times the larger bound's size) this makes the span at
/// least `1e-12` times the larger of 1 and the bounds' sizes, so a pixel step is still a change
/// in `f64`.
fn drawable_span((min, max): (f64, f64)) -> bool {
    let span = max - min;
    span.is_finite() && span >= 1e-12
}

/// The size of one pixel of the pane in data units: the x range's width over the pane's width,
/// the y range's over its height. The pane's size is clamped to at least one pixel
/// by [`resized`], so the pixel is never infinite or NaN.
fn pixel(state: &AppState) -> (f64, f64) {
    let view = state.session.plot_view();
    (
        (view.x.1 - view.x.0) / state.plot.pane.0 as f64,
        (view.y.1 - view.y.0) / state.plot.pane.1 as f64,
    )
}

/// Clamps the current curve's index to the last curve — 0 when there is none — so that it always
/// stays valid (an undo can shrink the plot), and returns the clamped index.
fn clamp_current(state: &mut AppState) -> usize {
    let len = state.session.curves().len();
    let current = if len == 0 {
        0
    } else {
        state.plot.current.min(len - 1)
    };
    state.plot.current = current;
    current
}

/// The index `delta` away from `current` among `len` curves, with wrap.
fn step_index(current: usize, delta: i64, len: usize) -> usize {
    (current as i64 + delta).rem_euclid(len as i64) as usize
}

/// Scales `range` by `factor` around the point `p`, which stays fixed.
fn scale_at(range: (f64, f64), p: f64, factor: f64) -> (f64, f64) {
    (p + (range.0 - p) * factor, p + (range.1 - p) * factor)
}

/// Scales `range` by `factor` around its centre.
fn scale_around_centre(range: (f64, f64), factor: f64) -> (f64, f64) {
    scale_at(range, (range.0 + range.1) / 2.0, factor)
}

/// The same range size as `range`, centred on `c`.
fn centre_on(range: (f64, f64), c: f64) -> (f64, f64) {
    let half = (range.1 - range.0) / 2.0;
    (c - half, c + half)
}

/// The current curve classified and compiled in the session's angle unit — a discrete one as
/// its dots — or the classification/compile error's message.
fn traced(state: &AppState) -> Result<CompiledCurve, String> {
    let Some(curve) = state.session.curves().get(state.plot.current) else {
        return Err(state.tr("msg-no-curves", "no curves"));
    };
    compile_session_curve(curve, angle(state))
        .map_err(|error| localize::plot_error(state.lang(), &error))
}

/// The current curve's parameter range `(min, max)`: `Curve.range` evaluated as
/// constants, `(−π, π)` when absent or not evaluable.
fn curve_range(state: &AppState) -> (f64, f64) {
    let curve = state.session.curves().get(state.plot.current);
    acas_plot::param_range(curve.and_then(|curve| curve.range.as_ref()), angle(state))
}

/// Sets the cross's coordinate `axis` to `value` when it is finite, leaving the cross unchanged
/// otherwise.
fn set_cross_finite(state: &mut AppState, axis: usize, value: f64) {
    if value.is_finite() {
        state.plot.cross[axis] = value;
    }
}

/// The cross's y on an explicit curve, f(cross x), when finite.
fn follow_explicit(state: &mut AppState, f: &Compiled) {
    set_cross_finite(state, 1, f.eval(&[state.plot.cross[0]]));
}

/// The cross at the parametric curve's `(x(t), y(t))`; a non-finite coordinate leaves the cross
/// unchanged.
fn set_param_point(state: &mut AppState, x: &Compiled, y: &Compiled) {
    let t = state.plot.trace_t;
    set_cross_finite(state, 0, x.eval(&[t]));
    set_cross_finite(state, 1, y.eval(&[t]));
}

/// Starts tracing a parametric curve at the middle of its range: `trace_t` becomes the middle
/// and the cross becomes `(x(t), y(t))`.
fn trace_parametric(state: &mut AppState, x: &Compiled, y: &Compiled) {
    let (lo, hi) = curve_range(state);
    state.plot.trace_t = (lo + hi) / 2.0;
    set_param_point(state, x, y);
}

/// While tracing, the cross's y follows the current curve — f(cross x) on an explicit one, y(t) on
/// a parametric one; a non-finite value leaves it unchanged.
fn follow_y(state: &mut AppState) {
    match traced(state) {
        Ok(CompiledCurve::Explicit(f)) => follow_explicit(state, &f),
        Ok(CompiledCurve::Parametric(_, y)) => {
            set_cross_finite(state, 1, y.eval(&[state.plot.trace_t]))
        }
        _ => {}
    }
}

/// One horizontal step of the traced cross, `pixels` pixels (negative to the left): on an
/// explicit curve the cross's x moves by that many pixels and y = f(x); on a parametric one the
/// parameter steps by (range width)/(pane width) per pixel — the pane's size is clamped to at
/// least one pixel by [`resized`] — and the cross becomes (x(t), y(t)). A
/// non-finite new coordinate leaves the cross and `trace_t` unchanged.
fn step_along(state: &mut AppState, pixels: f64) {
    match traced(state) {
        Ok(CompiledCurve::Explicit(f)) => {
            let x = state.plot.cross[0] + pixels * pixel(state).0;
            if x.is_finite() {
                state.plot.cross[0] = x;
                follow_explicit(state, &f);
            }
        }
        Ok(CompiledCurve::Parametric(x, y)) => {
            let (lo, hi) = curve_range(state);
            let t = state.plot.trace_t + pixels * (hi - lo) / state.plot.pane.0 as f64;
            if t.is_finite() {
                state.plot.trace_t = t;
                set_param_point(state, &x, &y);
            }
        }
        _ => {}
    }
}

/// `↑`/`↓` while tracing: the curve `delta` away (with wrap) becomes the traced one. The cross
/// keeps its x on an explicit curve and follows the new curve; an implicit one, a region, a
/// point set or a discrete curve ends the trace.
fn switch_curve(state: &mut AppState, delta: i64) {
    if state.session.curves().is_empty() {
        state.plot.trace = false;
        return;
    }
    let len = state.session.curves().len();
    let current = clamp_current(state);
    state.plot.current = step_index(current, delta, len);
    match traced(state) {
        // Only a continuous curve can be traced; anything else — an implicit curve, a region, a
        // point set, a discrete one, a failure — ends the trace.
        Ok(CompiledCurve::Explicit(f)) => follow_explicit(state, &f),
        Ok(CompiledCurve::Parametric(x, y)) => trace_parametric(state, &x, &y),
        _ => state.plot.trace = false,
    }
}
