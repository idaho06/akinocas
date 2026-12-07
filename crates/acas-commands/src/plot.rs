//! The plot commands (implementation-plan P7.9 loop a; ADR 0028 §1–3, §5, §7): `P` adds the
//! highlighted entry — or the selected part — to the plot as written, with the session's
//! definitions expanded and without the engine; the first `P` opens the pane Beside and enters
//! Plot mode; `Esc` leaves Plot mode; the pane's place cycles; Clear plot removes every curve.
//!
//! Loop b (ADR 0028 §10–13) adds the Plot-mode keys and the mouse actions: the cross, the zoom,
//! centre and reset, trace, the current curve, and the status line's cross.
//!
//! Loop c (ADR 0028 §12) adds the forms of two App commands: `plot.options` (O) sets the view's
//! bounds, the aspect lock and the grid, and a parametric `plot.add` (P) asks for the
//! parameter's range before the curve is added.
//!
//! Loop d (ADR 0028 §1; implementation-plan P7.9 loop d) adds the simplify-first preference: with
//! `AppState::plot_simplify` on, `plot.add` sends a Simplify job on the expanded target instead of
//! plotting at once, and the job's reply becomes the curve.

use std::f64::consts::PI;

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name};
use acas_plot::{Angle, Compiled, CurveKind, PlotError};
use acas_session::{AngleUnit, Curve, EntryId, PanePlace, PlotView};

use crate::effect::Effect;
use crate::env::env_from;
use crate::form::{self, FieldKind, FormField, FormState};
use crate::run;
use crate::select;
use crate::spec::{ArgKind, ChoiceOption, CommandId, CommandSpec, Mode};
use crate::state::AppState;
use crate::update::{highlighted_expr_ref, refuse_if_busy};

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
    /// A parametric `plot.add` waiting for its range form's submit (implementation-plan P7.9
    /// loop c; ADR 0028 §12): what the submit needs to finish the job.
    pub(crate) pending: Option<PendingAdd>,
}

/// A parametric `plot.add` whose range form is open (implementation-plan P7.9 loop c;
/// ADR 0028 §12): the target with the session's definitions expanded, the source entry, and
/// the parameter the form's fields are named after.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PendingAdd {
    /// The target expression with the session's definitions expanded.
    pub(crate) expr: Expr,
    /// The entry the curve is plotted from, for the legend.
    pub(crate) source: Option<EntryId>,
    /// The parameter of the parametric curve.
    pub(crate) param: Name,
}

impl Default for PlotState {
    /// The cross at `(1, 1)` (Derive, derive-reference §2e), a 600 × 400 px pane until the app
    /// reports its size (P), no trace, the first curve, no pending add.
    fn default() -> Self {
        Self {
            cross: [1.0, 1.0],
            pane: (600, 400),
            trace: false,
            current: 0,
            trace_t: 0.0,
            pending: None,
        }
    }
}

/// `plot.add` (P; the Plot menu's Plot selection): the highlighted entry's expression — the
/// selected part in Select mode, the whole entry otherwise ([`select::command_target`]) — as a
/// new curve of the plot, and then Plot mode with the selection cleared. The curve is the target
/// with the definitions expanded (ADR 0028 §1), classified and compiled as acas-plot says
/// (§5–6); anything that cannot be plotted is refused with `Plot: <reason>` on the status line,
/// and nothing changes — no curve, no pane, no mode. The pane opens Beside when it is Hidden
/// (§3); otherwise it stays where it is. A parametric curve first opens its parameter-range
/// form (loop c; ADR 0028 §12; derive-reference §8) and is added on the form's submit, not now.
/// Plotting needs no engine, so it is not refused while a job runs (ADR 0028 §1) — unless
/// `AppState::plot_simplify` is on (loop d; ADR 0028 §1; implementation-plan P7.9 loop d): then
/// `P` is refused with the busy message while a job runs, and otherwise sends ONE Simplify job
/// on the expanded expression ([`run::start_plot_simplify`]) — no curve, mode or pane change now;
/// the job's reply becomes the curve (see [`add_simplified`]). Returns the job's one
/// [`Effect::RunEngine`], or no effects.
pub(crate) fn add(state: &mut AppState) -> Vec<Effect> {
    // Simplify-first: refused while a job runs, like any engine command (ADR 0027 §2;
    // implementation-plan P7.9 loop d; ADR 0028 §1) — the busy message, nothing else happens.
    if state.plot_simplify && refuse_if_busy(state) {
        return Vec::new();
    }
    let Some(expr) = highlighted_expr_ref(state) else {
        return Vec::new();
    };
    let source = state.highlight;
    let (target, _) = select::command_target(expr, state.selection.as_ref());
    let (expanded, kind) = match classify_target(state, &target) {
        Ok(classified) => classified,
        Err(error) => {
            state.error(format!("Plot: {error}"));
            return Vec::new();
        }
    };
    // Simplify-first (implementation-plan P7.9 loop d; ADR 0028 §1): the target is plottable, so
    // one Simplify job goes out on the expanded expression and the reply becomes the curve.
    if state.plot_simplify {
        return run::start_plot_simplify(state, expanded, source);
    }
    if let CurveKind::Parametric { param, .. } = &kind {
        // A parametric curve asks for its parameter range first (derive-reference §8;
        // implementation-plan P7.9 loop c; ADR 0028 §12): nothing is added yet — the form's
        // submit finishes the job through the pending add.
        state.plot.pending = Some(PendingAdd {
            expr: expanded,
            source,
            param: param.clone(),
        });
        open_range_form(state, param);
        return Vec::new();
    }
    finish_add(
        state,
        Curve {
            expr: expanded,
            source,
            range: None,
        },
    );
    Vec::new()
}

/// The reply of a `plot.add` simplify-first job (implementation-plan P7.9 loop d; ADR 0028 §1):
/// the engine's first result `expr` is expanded, classified and compiled again, exactly as
/// [`add`] does with its target. A parametric result opens its parameter-range form as `add`
/// does (through `pending` and [`open_range_form`]); anything else is added at once through
/// [`finish_add`] as the curve of the source entry `source`, with no range — the pane opens
/// Beside when Hidden and the mode becomes Plot. A result that cannot be plotted is refused with
/// `Plot: <reason>` and nothing changes — no curve, no pane, no mode. The engine's `note`, when
/// there is one, is shown once the curve is decided. Nothing is appended to the entries.
pub(crate) fn add_simplified(
    state: &mut AppState,
    expr: Expr,
    source: Option<EntryId>,
    note: Option<String>,
) {
    match classify_target(state, &expr) {
        Ok((expanded, kind)) => {
            if let CurveKind::Parametric { param, .. } = &kind {
                state.plot.pending = Some(PendingAdd {
                    expr: expanded,
                    source,
                    param: param.clone(),
                });
                open_range_form(state, param);
            } else {
                finish_add(
                    state,
                    Curve {
                        expr: expanded,
                        source,
                        range: None,
                    },
                );
            }
            if let Some(note) = note {
                state.info(note);
            }
        }
        Err(error) => state.error(format!("Plot: {error}")),
    }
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

/// The target `target` with the session's definitions expanded, classified with
/// [`acas_plot::classify`], and every expression of the kind compiled with [`acas_plot::compile`]
/// over its variables in the session's angle unit (ADR 0028 §1, §5–6) — or the first failure's
/// message, for `Plot: <reason>` on the status line.
fn classify_target(state: &AppState, target: &Expr) -> Result<(Expr, CurveKind), String> {
    let expanded = env_from(state.session.definitions())
        .expand(target)
        .map_err(|error| error.to_string())?;
    let kind = acas_plot::classify(&expanded).map_err(|error| error.to_string())?;
    compile_kind(&kind, angle_of(state.session.settings().angle_unit))
        .map_err(|error| error.to_string())?;
    Ok((expanded, kind))
}

/// The rest of `plot.add` once its curve is decided (ADR 0028 §3, §11): the curve is added and
/// becomes the current one, the pane opens Beside when it is Hidden, the selection is cleared
/// and the mode becomes Plot.
fn finish_add(state: &mut AppState, curve: Curve) {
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

// ---------------------------------------------------------------- the forms of loop c

/// `plot.options` (O; the Plot menu's Plot options…): opens the options form (ADR 0028 §12;
/// implementation-plan P7.9 loop c) — the view's four bounds as expression fields and the aspect
/// lock and the grid as No/Yes choice fields, pre-filled with the current view. The form has no
/// expression field (see [`form::open_fields`]).
pub(crate) fn options(state: &mut AppState) {
    let view = *state.session.plot_view();
    let bound = |name: &str, label: &str, value: f64| FormField {
        name: name.to_string(),
        label: label.to_string(),
        kind: FieldKind::Arg(ArgKind::Expr { default: None }),
        text: format!("{value}"),
        error: None,
    };
    let choice = |name: &str, label: &str, on: bool| {
        let text = if on { "Yes" } else { "No" };
        FormField {
            name: name.to_string(),
            label: label.to_string(),
            kind: FieldKind::Arg(ArgKind::Choice {
                options: yes_no_options(),
                default: text.to_string(),
            }),
            text: text.to_string(),
            error: None,
        }
    };
    form::open_fields(
        state,
        CommandId::new("plot.options"),
        vec![
            bound("xmin", "x min", view.x.0),
            bound("xmax", "x max", view.x.1),
            bound("ymin", "y min", view.y.0),
            bound("ymax", "y max", view.y.1),
            choice("lock", "Aspect lock", view.lock_aspect),
            choice("grid", "Grid", view.grid),
        ],
    );
}

/// The No/Yes options of the options form's choice fields, with the letters that pick them.
fn yes_no_options() -> Vec<ChoiceOption> {
    vec![
        ChoiceOption {
            label: "No".to_string(),
            letter: 'n',
            needs: None,
        },
        ChoiceOption {
            label: "Yes".to_string(),
            letter: 'y',
            needs: None,
        },
    ]
}

/// `form.submit` of the `plot.options` form (ADR 0028 §12; implementation-plan P7.9 loop c):
/// each of the four bounds is parsed and evaluated as a constant — a parse error, a free
/// variable or a non-finite value sets that field's error — and a min not below its max sets
/// the max field's error (`must be more than x min`/`must be more than y min`); the form stays
/// open and the view is unchanged. On success the view is set through
/// [`acas_session::Session::set_plot_view`] — not undoable (ADR 0028 §7) — and the form closes
/// back to the mode it was opened from (`return_mode`).
pub(crate) fn submit_options(
    state: &mut AppState,
    spec: &CommandSpec,
    mut form: FormState,
) -> Vec<Effect> {
    let angle = angle_of(state.session.settings().angle_unit);
    let mut bounds = [0.0; 4];
    let mut valid = true;
    for index in 0..4 {
        let text = form.fields[index].text.clone();
        match parse_bound(&text, &state.session.parse_context(), angle) {
            Ok((_, value)) => bounds[index] = value,
            Err(message) => {
                form.fields[index].error = Some(message);
                valid = false;
            }
        }
    }
    if valid {
        if bounds[0] >= bounds[1] {
            form.fields[1].error = Some("must be more than x min".to_string());
            valid = false;
        }
        if bounds[2] >= bounds[3] {
            form.fields[3].error = Some("must be more than y min".to_string());
            valid = false;
        }
    }
    if !valid {
        return keep_open(state, spec, form);
    }
    let view = PlotView {
        x: (bounds[0], bounds[1]),
        y: (bounds[2], bounds[3]),
        lock_aspect: form.fields[4].text == "Yes",
        grid: form.fields[5].text == "Yes",
    };
    state.session.set_plot_view(view);
    form::close(state);
    Vec::new()
}

/// Opens `plot.add`'s parameter-range form for the parameter `param` (derive-reference §8;
/// implementation-plan P7.9 loop c; ADR 0028 §12): two expression fields `min`/`max`, labelled
/// after the parameter (`t min`, `t max`) and defaulting to −π..π. Nothing is plotted yet — the
/// pending add in [`PlotState::pending`] is finished by the submit.
fn open_range_form(state: &mut AppState, param: &Name) {
    let field = |name: &str, text: &str| FormField {
        name: name.to_string(),
        label: format!("{} {name}", param.as_str()),
        kind: FieldKind::Arg(ArgKind::Expr { default: None }),
        text: text.to_string(),
        error: None,
    };
    form::open_fields(
        state,
        CommandId::new("plot.add"),
        vec![field("min", "-pi"), field("max", "pi")],
    );
}

/// `form.submit` of `plot.add`'s parameter-range form (implementation-plan P7.9 loop c;
/// ADR 0028 §12): each bound is parsed and evaluated as a constant — a failure sets that
/// field's error — and a min not below its max sets the max field's error (`must be more than
/// t min`); the form stays open and nothing is plotted. On success the pending curve is added
/// with the range as typed, kept as the two parsed expressions, and the rest of `plot.add`
/// follows ([`finish_add`]): the curve becomes the current one, the pane opens Beside when it
/// is Hidden, the selection is cleared and the mode becomes Plot.
pub(crate) fn submit_range(
    state: &mut AppState,
    spec: &CommandSpec,
    mut form: FormState,
) -> Vec<Effect> {
    // The pending add is only taken on success, so a refused submit can be tried again.
    let Some(pending) = state.plot.pending.clone() else {
        form::close(state);
        return Vec::new();
    };
    let angle = angle_of(state.session.settings().angle_unit);
    let mut bounds: Vec<(Expr, f64)> = Vec::with_capacity(form.fields.len());
    for index in 0..form.fields.len() {
        let text = form.fields[index].text.clone();
        match parse_bound(&text, &state.session.parse_context(), angle) {
            Ok(bound) => bounds.push(bound),
            Err(message) => {
                form.fields[index].error = Some(message);
            }
        }
    }
    if bounds.len() == 2 && bounds[0].1 < bounds[1].1 {
        let curve = Curve {
            expr: pending.expr,
            source: pending.source,
            range: Some((bounds[0].0.clone(), bounds[1].0.clone())),
        };
        state.plot.pending = None;
        form::close(state);
        finish_add(state, curve);
        return Vec::new();
    }
    if bounds.len() == 2 {
        form.fields[1].error = Some(format!("must be more than {} min", pending.param.as_str()));
    }
    keep_open(state, spec, form)
}

/// Puts `form` back as the open form, with `<name>: check the form` on the status line as the
/// math forms' submit does (ADR 0027 §13): a submit that keeps the form open.
fn keep_open(state: &mut AppState, spec: &CommandSpec, form: FormState) -> Vec<Effect> {
    state.error(format!("{}: check the form", spec.name));
    state.form = Some(form);
    Vec::new()
}

/// The form field text `text` parsed with `ctx` into the expression as typed and evaluated as a
/// constant in the angle unit `angle` (implementation-plan P7.9 loop c): `Ok((expr, value))`
/// when it parses, has no free variable and evaluates to a finite number; `Err(message)` — the
/// parse error's text, the plot error's text, or `not a finite constant` — for the field's error.
fn parse_bound(text: &str, ctx: &ParseContext, angle: Angle) -> Result<(Expr, f64), String> {
    let expr = parse(text.trim(), ctx).map_err(|error| error.to_string())?;
    let value = acas_plot::compile(&expr, &[], angle)
        .map_err(|error| error.to_string())?
        .eval(&[]);
    if value.is_finite() {
        Ok((expr, value))
    } else {
        Err("not a finite constant".to_string())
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
