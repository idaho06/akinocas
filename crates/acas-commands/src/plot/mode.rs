//! Plot mode (implementation-plan P7.9 loop b; ADR 0028 §10–13): the cross keys and the mouse
//! actions, the zoom, centre and reset, trace, and the current curve.

use std::f64::consts::PI;

use acas_expr::Expr;
use acas_plot::{Angle, Compiled};
use acas_session::PlotView;

use crate::spec::Mode;
use crate::state::AppState;

use super::{Traced, angle_of, compile_kind};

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

/// `Action::PlotResized` (implementation-plan P7.9 loop b; ADR 0028 §11): the pane was drawn at
/// this size in pixels; an arrow moves the cross one pixel of it.
pub(crate) fn resized(state: &mut AppState, width: u32, height: u32) {
    state.plot.pane = (width, height);
}

/// `Action::PlotPan`: a drag moved the view by `(dx, dy)` in data units — added to both ends of
/// both ranges (ADR 0028 §10). Not undoable (ADR 0028 §7), and the message is kept.
pub(crate) fn pan(state: &mut AppState, dx: f64, dy: f64) {
    set_view(state, |view| {
        view.x.0 += dx;
        view.x.1 += dx;
        view.y.0 += dy;
        view.y.1 += dy;
    });
}

/// `Action::PlotZoomAt`: a wheel step scaled both ranges by `factor` around the point `(x, y)`,
/// which stays where it is (ADR 0028 §10). Not undoable, and the message is kept.
pub(crate) fn zoom_at(state: &mut AppState, x: f64, y: f64, factor: f64) {
    set_view(state, |view| {
        view.x = scale_at(view.x, x, factor);
        view.y = scale_at(view.y, y, factor);
    });
}

/// `Action::PlotSetCross`: a click placed the cross at `(x, y)` and the app entered Plot mode
/// (ADR 0028 §10). While tracing only x is taken and y follows the curve (see [`follow_y`]). Not
/// undoable, and the message is kept.
pub(crate) fn set_cross(state: &mut AppState, x: f64, y: f64) {
    // Under a form, the menu or the palette the click changes nothing: it must not take the
    // keys from them (implementation-plan P7.12, the owner's P7.11 live check).
    if !matches!(state.mode, Mode::Home | Mode::Select | Mode::Plot) {
        return;
    }
    clamp_current(state);
    state.plot.cross[0] = x;
    if state.plot.trace {
        follow_y(state);
    } else {
        state.plot.cross[1] = y;
    }
    state.mode = Mode::Plot;
}

/// A cross arrow (`plot.cross_*`): `pixels` pixels of the pane — one, ten with `Shift` (ADR 0028
/// §11). Not tracing, the arrow moves the cross in its direction, up adding to y. Tracing, `←`/`→`
/// move along the current curve ([`step_along`]) and `↑`/`↓` switch the traced curve
/// ([`switch_curve`]; derive-reference §8).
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
        Dir::Left => state.plot.cross[0] -= step * px,
        Dir::Right => state.plot.cross[0] += step * px,
        Dir::Up => state.plot.cross[1] += step * py,
        Dir::Down => state.plot.cross[1] -= step * py,
    }
}

/// A zoom key (`plot.zoom_*`): the ranges of `axes` scale by `factor` — ½ in, 2 out — around the
/// VIEW'S CENTRE, not the cross (implementation-plan P7.9 loop b; derive-reference §2e; ADR 0028
/// §10). Through [`set_view`], so not undoable and the options are kept.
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

/// `plot.center` (C): the same range sizes, centred on the cross (derive-reference §2e).
pub(crate) fn center(state: &mut AppState) {
    let [cx, cy] = state.plot.cross;
    set_view(state, |view| {
        view.x = centre_on(view.x, cx);
        view.y = centre_on(view.y, cy);
    });
}

/// `plot.reset` (R): the default ranges (−5..5 on both axes), keeping the aspect lock and the
/// grid (ADR 0028 §7).
pub(crate) fn reset(state: &mut AppState) {
    let default = PlotView::default();
    set_view(state, |view| {
        view.x = default.x;
        view.y = default.y;
    });
}

/// `plot.trace` (F3/T): toggles tracing the current curve (ADR 0028 §13). Off, it ends the trace;
/// on with no curves, the error `Trace: no curves`; on an implicit curve, the error `Trace: not
/// for implicit curves` and no trace; on an explicit one, the cross's y becomes f(cross x); on a
/// parametric one, the parameter starts at the middle of the curve's range and the cross becomes
/// (x(t), y(t)).
pub(crate) fn trace(state: &mut AppState) {
    if state.plot.trace {
        state.plot.trace = false;
        return;
    }
    if state.session.curves().is_empty() {
        state.error("Trace: no curves");
        return;
    }
    clamp_current(state);
    match traced(state) {
        Err(error) => state.error(format!("Trace: {error}")),
        Ok(Traced::Implicit) => state.error("Trace: not for implicit curves"),
        Ok(Traced::Explicit(f)) => {
            state.plot.trace = true;
            follow_explicit(state, &f);
        }
        Ok(Traced::Parametric(x, y)) => {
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

/// `plot.delete_curve` (Delete): removes the current curve, undoably (ADR 0028 §7), and clamps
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

// ---------------------------------------------------------------- the helpers of loop b

/// Replaces the session's plot view with the current one changed by `change`, through
/// [`acas_session::Session::set_plot_view`]: not undoable (ADR 0028 §7), and the options (aspect
/// lock, grid) are kept.
fn set_view(state: &mut AppState, change: impl FnOnce(&mut PlotView)) {
    let mut view = *state.session.plot_view();
    change(&mut view);
    state.session.set_plot_view(view);
}

/// The size of one pixel of the pane in data units: the x range's width over the pane's width,
/// the y range's over its height (implementation-plan P7.9 loop b; ADR 0028 §11).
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

/// The current curve classified and compiled in the session's angle unit (ADR 0028 §5–6), or
/// the classification/compile error's message.
fn traced(state: &AppState) -> Result<Traced, String> {
    let Some(curve) = state.session.curves().get(state.plot.current) else {
        return Err("no curves".to_string());
    };
    let kind = acas_plot::classify(&curve.expr).map_err(|error| error.to_string())?;
    compile_kind(&kind, angle_of(state)).map_err(|error| error.to_string())
}

/// The current curve's parameter range `(min, max)`: `Curve.range`'s two expressions compiled
/// with no variables and evaluated, `(−π, π)` when the range is absent (implementation-plan P7.9
/// loop b; ADR 0028 §13).
fn curve_range(state: &AppState) -> (f64, f64) {
    let Some(curve) = state.session.curves().get(state.plot.current) else {
        return (-PI, PI);
    };
    let angle = angle_of(state);
    match &curve.range {
        Some((lo, hi)) => (
            eval_const(lo, angle).unwrap_or(-PI),
            eval_const(hi, angle).unwrap_or(PI),
        ),
        None => (-PI, PI),
    }
}

/// `expr` compiled with no variables and evaluated, when that is finite.
fn eval_const(expr: &Expr, angle: Angle) -> Option<f64> {
    let value = acas_plot::compile(expr, &[], angle).ok()?.eval(&[]);
    value.is_finite().then_some(value)
}

/// Sets the cross's coordinate `axis` to `value` when it is finite, leaving the cross unchanged
/// otherwise (ADR 0028 §13).
fn set_cross_finite(state: &mut AppState, axis: usize, value: f64) {
    if value.is_finite() {
        state.plot.cross[axis] = value;
    }
}

/// The cross's y on an explicit curve, f(cross x), when finite (ADR 0028 §13).
fn follow_explicit(state: &mut AppState, f: &Compiled) {
    set_cross_finite(state, 1, f.eval(&[state.plot.cross[0]]));
}

/// The cross at the parametric curve's `(x(t), y(t))`; a non-finite coordinate leaves the cross
/// unchanged (ADR 0028 §13).
fn set_param_point(state: &mut AppState, x: &Compiled, y: &Compiled) {
    let t = state.plot.trace_t;
    set_cross_finite(state, 0, x.eval(&[t]));
    set_cross_finite(state, 1, y.eval(&[t]));
}

/// Starts tracing a parametric curve at the middle of its range: `trace_t` becomes the middle
/// and the cross becomes `(x(t), y(t))` (ADR 0028 §13).
fn trace_parametric(state: &mut AppState, x: &Compiled, y: &Compiled) {
    let (lo, hi) = curve_range(state);
    state.plot.trace_t = (lo + hi) / 2.0;
    set_param_point(state, x, y);
}

/// While tracing, the cross's y follows the current curve — f(cross x) on an explicit one, y(t) on
/// a parametric one; a non-finite value leaves it unchanged (ADR 0028 §13).
fn follow_y(state: &mut AppState) {
    match traced(state) {
        Ok(Traced::Explicit(f)) => follow_explicit(state, &f),
        Ok(Traced::Parametric(_, y)) => set_cross_finite(state, 1, y.eval(&[state.plot.trace_t])),
        _ => {}
    }
}

/// One horizontal step of the traced cross, `pixels` pixels (negative to the left): on an
/// explicit curve the cross's x moves by that many pixels and y = f(x); on a parametric one the
/// parameter steps by (range width)/(pane width) per pixel and the cross becomes (x(t), y(t))
/// (implementation-plan P7.9 loop b; ADR 0028 §13). A non-finite value leaves the cross's y
/// unchanged.
fn step_along(state: &mut AppState, pixels: f64) {
    match traced(state) {
        Ok(Traced::Explicit(f)) => {
            state.plot.cross[0] += pixels * pixel(state).0;
            follow_explicit(state, &f);
        }
        Ok(Traced::Parametric(x, y)) => {
            let (lo, hi) = curve_range(state);
            state.plot.trace_t += pixels * (hi - lo) / state.plot.pane.0 as f64;
            set_param_point(state, &x, &y);
        }
        _ => {}
    }
}

/// `↑`/`↓` while tracing: the curve `delta` away (with wrap) becomes the traced one
/// (derive-reference §8). The cross keeps its x on an explicit curve and follows the new curve;
/// an implicit one ends the trace (ADR 0028 §13).
fn switch_curve(state: &mut AppState, delta: i64) {
    if state.session.curves().is_empty() {
        state.plot.trace = false;
        return;
    }
    let len = state.session.curves().len();
    let current = clamp_current(state);
    state.plot.current = step_index(current, delta, len);
    match traced(state) {
        Ok(Traced::Implicit) | Err(_) => state.plot.trace = false,
        Ok(Traced::Explicit(f)) => follow_explicit(state, &f),
        Ok(Traced::Parametric(x, y)) => trace_parametric(state, &x, &y),
    }
}
