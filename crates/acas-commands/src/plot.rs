//! The plot commands (implementation-plan P7.9 loop a; ADR 0028 §1–3, §5, §7): `P` adds the
//! highlighted entry — or the selected part — to the plot as written, with the session's
//! definitions expanded and without the engine; the first `P` opens the pane Beside and enters
//! Plot mode; `Esc` leaves Plot mode; the pane's place cycles; Clear plot removes every curve.
//!
//! Loop b (ADR 0028 §10–13) adds the Plot-mode keys and the mouse actions: the cross, the zoom,
//! centre and reset, trace, the current curve, and the status line's cross.

use std::f64::consts::PI;

use acas_expr::Expr;
use acas_expr::build::{neg, sym};
use acas_plot::{Angle, Compiled, CurveKind, PlotError};
use acas_session::{AngleUnit, Curve, EntryId, PanePlace, PlotView};

use crate::env::env_from;
use crate::select;
use crate::spec::Mode;
use crate::state::AppState;
use crate::update::highlighted_expr_ref;

/// The plot pane's interaction state (implementation-plan P7.9 loop b; ADR 0028 §11, §13): the
/// cross, the pane's size in pixels, trace and the current curve. Not saved, not undone.
#[derive(Clone, Debug, PartialEq)]
pub struct PlotState {
    /// The cross in data coordinates; `(1, 1)` at first, as in Derive.
    pub cross: [f64; 2],
    /// The pane's size in pixels (width, height), as last drawn; an arrow moves the cross one
    /// pixel of it.
    pub pane: (u32, u32),
    /// Whether the cross follows the current curve.
    pub trace: bool,
    /// The current curve's index in the session's curves: the one traced and deleted.
    pub current: usize,
    /// The parameter of the traced point on a parametric curve.
    pub trace_t: f64,
}

impl Default for PlotState {
    /// The cross at `(1, 1)` (Derive, derive-reference §2e), a 600 × 400 px pane until the app
    /// reports its size (P), no trace, the first curve.
    fn default() -> Self {
        Self {
            cross: [1.0, 1.0],
            pane: (600, 400),
            trace: false,
            current: 0,
            trace_t: 0.0,
        }
    }
}

/// `plot.add` (P; the Plot menu's Plot selection): the highlighted entry's expression — the
/// selected part in Select mode, the whole entry otherwise ([`select::command_target`]) — as a
/// new curve of the plot, and then Plot mode with the selection cleared. The curve is the target
/// with the definitions expanded (ADR 0028 §1), classified and compiled as acas-plot says
/// (§5–6); anything that cannot be plotted is refused with `Plot: <reason>` on the status line,
/// and nothing changes — no curve, no pane, no mode. The pane opens Beside when it is Hidden
/// (§3); otherwise it stays where it is. A parametric curve gets the range −π..π (derive-reference
/// §8). Plotting needs no engine, so it is not refused while a job runs (ADR 0028 §1).
pub(crate) fn add(state: &mut AppState) {
    let Some(expr) = highlighted_expr_ref(state) else {
        return;
    };
    let source = state.highlight;
    let (target, _) = select::command_target(expr, state.selection.as_ref());
    let Some(curve) = curve_for(state, &target, source) else {
        return;
    };
    state.session.add_curve(curve);
    // The new curve becomes the current one (implementation-plan P7.9 loop b; ADR 0028 §11).
    state.plot.current = state.session.curves().len() - 1;
    if state.session.pane() == PanePlace::Hidden {
        state.session.set_pane(PanePlace::Beside);
    }
    state.selection = None;
    state.mode = Mode::Plot;
    state.message = None;
}

/// `plot.exit` (Esc in Plot mode): back to the algebra window; the pane and the curves stay,
/// the trace ends (ADR 0028 §3, §13).
pub(crate) fn exit(state: &mut AppState) {
    state.plot.trace = false;
    state.mode = Mode::Home;
}

/// `plot.clear` (the Plot menu's Clear plot): removes every curve, undoably (ADR 0028 §7); the
/// pane and the mode stay; the current curve goes back to 0 and the trace ends.
pub(crate) fn clear(state: &mut AppState) {
    state.session.clear_curves();
    state.plot.current = 0;
    state.plot.trace = false;
}

/// `view.plot_pane` (View ▸ Show/hide plot pane): cycles the pane's place Hidden → Beside →
/// Under → Hidden (ADR 0028 §3); when it becomes Hidden while the app is in Plot mode, the mode
/// goes Home — there is no pane to plot on.
pub(crate) fn cycle_pane(state: &mut AppState) {
    let next = match state.session.pane() {
        PanePlace::Hidden => PanePlace::Beside,
        PanePlace::Beside => PanePlace::Under,
        PanePlace::Under => PanePlace::Hidden,
    };
    state.session.set_pane(next);
    if next == PanePlace::Hidden && state.mode == Mode::Plot {
        state.mode = Mode::Home;
    }
}

/// The curve `target` plots as, with `source` as its entry, or `None` — after setting the status
/// message `Plot: <reason>` — when it cannot be plotted (ADR 0028 §1, §5–6); [`build_curve`]
/// builds the curve.
fn curve_for(state: &mut AppState, target: &Expr, source: Option<EntryId>) -> Option<Curve> {
    match build_curve(state, target, source) {
        Ok(curve) => Some(curve),
        Err(error) => {
            state.error(format!("Plot: {error}"));
            None
        }
    }
}

/// The curve `target` plots as, with `source` as its entry: the target with the session's
/// definitions expanded, classified with [`acas_plot::classify`], every expression of the kind
/// compiled with [`acas_plot::compile`] over its variables in the session's angle unit — or the
/// first failure's message (ADR 0028 §1, §5–6). A parametric curve gets the range `(−π, π)`;
/// the others none.
fn build_curve(state: &AppState, target: &Expr, source: Option<EntryId>) -> Result<Curve, String> {
    let expanded = env_from(state.session.definitions())
        .expand(target)
        .map_err(|error| error.to_string())?;
    let kind = acas_plot::classify(&expanded).map_err(|error| error.to_string())?;
    compile_kind(&kind, angle_of(state.session.settings().angle_unit))
        .map_err(|error| error.to_string())?;
    let range = match &kind {
        CurveKind::Parametric { .. } => Some((neg(sym("pi")), sym("pi"))),
        _ => None,
    };
    Ok(Curve {
        expr: expanded,
        source,
        range,
    })
}

/// Compiles every expression of `kind` over its variables in the angle unit `angle`, or the
/// first compile error (ADR 0028 §5–6): an explicit curve compiles its function over its
/// variable, a parametric one both coordinates over the parameter, an implicit one its function
/// over both axes.
fn compile_kind(kind: &CurveKind, angle: Angle) -> Result<(), PlotError> {
    match kind {
        CurveKind::Explicit { f, var } => {
            acas_plot::compile(f, std::slice::from_ref(var), angle)?;
        }
        CurveKind::Parametric { x, y, param } => {
            let vars = std::slice::from_ref(param);
            acas_plot::compile(x, vars, angle)?;
            acas_plot::compile(y, vars, angle)?;
        }
        CurveKind::Implicit { f, x, y } => {
            acas_plot::compile(f, &[x.clone(), y.clone()], angle)?;
        }
    }
    Ok(())
}

/// The plot evaluator's angle unit of the session's angle setting `unit` (ADR 0028 §6: in degrees
/// the trigonometric arguments are converted).
fn angle_of(unit: AngleUnit) -> Angle {
    match unit {
        AngleUnit::Radian => Angle::Radian,
        AngleUnit::Degree => Angle::Degree,
    }
}

// ---------------------------------------------------------------- Plot mode, loop b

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
            let y = f.eval(&[state.plot.cross[0]]);
            if y.is_finite() {
                state.plot.cross[1] = y;
            }
        }
        Ok(Traced::Parametric(x, y)) => {
            state.plot.trace = true;
            let (lo, hi) = curve_range(state);
            state.plot.trace_t = (lo + hi) / 2.0;
            set_param_point(state, &x, &y);
        }
    }
}

/// `plot.next_curve` (Tab): the next curve becomes the current one, with wrap.
pub(crate) fn next_curve(state: &mut AppState) {
    let len = state.session.curves().len();
    state.plot.current = if len == 0 {
        0
    } else {
        (state.plot.current + 1) % len
    };
}

/// `plot.delete_curve` (Delete): removes the current curve, undoably (ADR 0028 §7), and clamps
/// the current index to the new last curve — 0 when none is left, which also ends the trace.
pub(crate) fn delete_curve(state: &mut AppState) {
    let len = state.session.curves().len();
    if len == 0 {
        state.plot.current = 0;
        return;
    }
    let current = state.plot.current.min(len - 1);
    let _ = state.session.remove_curve(current);
    let len = state.session.curves().len();
    state.plot.current = if len == 0 { 0 } else { current.min(len - 1) };
    if len == 0 {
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
/// stays valid (an undo can shrink the plot).
fn clamp_current(state: &mut AppState) {
    let len = state.session.curves().len();
    state.plot.current = if len == 0 {
        0
    } else {
        state.plot.current.min(len - 1)
    };
}

/// Scales `range` by `factor` around the point `p`, which stays fixed.
fn scale_at(range: (f64, f64), p: f64, factor: f64) -> (f64, f64) {
    (p + (range.0 - p) * factor, p + (range.1 - p) * factor)
}

/// Scales `range` by `factor` around its centre.
fn scale_around_centre(range: (f64, f64), factor: f64) -> (f64, f64) {
    let centre = (range.0 + range.1) / 2.0;
    (
        centre + (range.0 - centre) * factor,
        centre + (range.1 - centre) * factor,
    )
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
    let angle = angle_of(state.session.settings().angle_unit);
    match acas_plot::classify(&curve.expr).map_err(|error| error.to_string())? {
        CurveKind::Explicit { f, var } => {
            let f = acas_plot::compile(&f, std::slice::from_ref(&var), angle)
                .map_err(|error| error.to_string())?;
            Ok(Traced::Explicit(f))
        }
        CurveKind::Parametric { x, y, param } => {
            let vars = std::slice::from_ref(&param);
            let x = acas_plot::compile(&x, vars, angle).map_err(|error| error.to_string())?;
            let y = acas_plot::compile(&y, vars, angle).map_err(|error| error.to_string())?;
            Ok(Traced::Parametric(x, y))
        }
        CurveKind::Implicit { .. } => Ok(Traced::Implicit),
    }
}

/// The current curve as a traced curve.
enum Traced {
    /// `y = f(var)`, compiled over its variable.
    Explicit(Compiled),
    /// `(x(t), y(t))`, both compiled over the parameter.
    Parametric(Compiled, Compiled),
    /// `f(x, y) = 0`: not traced.
    Implicit,
}

/// The current curve's parameter range `(min, max)`: `Curve.range`'s two expressions compiled
/// with no variables and evaluated, `(−π, π)` when the range is absent (implementation-plan P7.9
/// loop b; ADR 0028 §13).
fn curve_range(state: &AppState) -> (f64, f64) {
    let Some(curve) = state.session.curves().get(state.plot.current) else {
        return (-PI, PI);
    };
    let angle = angle_of(state.session.settings().angle_unit);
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

/// The cross at the parametric curve's `(x(t), y(t))`; a non-finite coordinate leaves the cross
/// unchanged (ADR 0028 §13).
fn set_param_point(state: &mut AppState, x: &Compiled, y: &Compiled) {
    let t = state.plot.trace_t;
    let px = x.eval(&[t]);
    let py = y.eval(&[t]);
    if px.is_finite() {
        state.plot.cross[0] = px;
    }
    if py.is_finite() {
        state.plot.cross[1] = py;
    }
}

/// While tracing, the cross's y follows the current curve — f(cross x) on an explicit one, y(t) on
/// a parametric one; a non-finite value leaves it unchanged (ADR 0028 §13).
fn follow_y(state: &mut AppState) {
    match traced(state) {
        Ok(Traced::Explicit(f)) => {
            let y = f.eval(&[state.plot.cross[0]]);
            if y.is_finite() {
                state.plot.cross[1] = y;
            }
        }
        Ok(Traced::Parametric(_, y)) => {
            let py = y.eval(&[state.plot.trace_t]);
            if py.is_finite() {
                state.plot.cross[1] = py;
            }
        }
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
            let px = pixel(state).0;
            state.plot.cross[0] += pixels * px;
            let y = f.eval(&[state.plot.cross[0]]);
            if y.is_finite() {
                state.plot.cross[1] = y;
            }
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
    let len = state.session.curves().len();
    if len == 0 {
        state.plot.trace = false;
        return;
    }
    let current = state.plot.current.min(len - 1);
    state.plot.current = (current as i64 + delta).rem_euclid(len as i64) as usize;
    match traced(state) {
        Ok(Traced::Implicit) | Err(_) => state.plot.trace = false,
        Ok(Traced::Explicit(f)) => {
            let y = f.eval(&[state.plot.cross[0]]);
            if y.is_finite() {
                state.plot.cross[1] = y;
            }
        }
        Ok(Traced::Parametric(x, y)) => {
            let (lo, hi) = curve_range(state);
            state.plot.trace_t = (lo + hi) / 2.0;
            set_param_point(state, &x, &y);
        }
    }
}
