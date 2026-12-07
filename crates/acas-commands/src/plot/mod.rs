//! The plot commands (implementation-plan P7.9 loop a; ADR 0028 §1–3, §5, §7): `P` adds the
//! highlighted entry — or the selected part — to the plot as written, with the session's
//! definitions expanded and without the engine; the first `P` opens the pane Beside and enters
//! Plot mode; `Esc` leaves Plot mode; the pane's place cycles; Clear plot removes every curve.
//!
//! Loop b (ADR 0028 §10–13) adds the Plot-mode keys and the mouse actions: the cross, the zoom,
//! centre and reset, trace, the current curve, and the status line's cross — see [`mode`].
//!
//! Loop c (ADR 0028 §12) adds the forms of two App commands: `plot.options` (O) sets the view's
//! bounds, the aspect lock and the grid, and a parametric `plot.add` (P) asks for the
//! parameter's range before the curve is added — see [`forms`].
//!
//! Loop d (ADR 0028 §1; implementation-plan P7.9 loop d) adds the simplify-first preference: with
//! `AppState::plot_simplify` on, `plot.add` sends a Simplify job on the expanded target instead of
//! plotting at once, and the job's reply becomes the curve.

mod forms;
mod mode;

pub(crate) use forms::*;
pub(crate) use mode::*;

use acas_expr::{Expr, Name};
use acas_plot::{Angle, Compiled, CurveKind, PlotError};
use acas_session::{AngleUnit, Curve, EntryId, PanePlace};

use crate::effect::Effect;
use crate::env::env_from;
use crate::run;
use crate::select;
use crate::spec::Mode;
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
    match classify_target(state, &target) {
        Ok((expanded, kind)) => {
            // Simplify-first (implementation-plan P7.9 loop d; ADR 0028 §1): the target is
            // plottable, so one Simplify job goes out on the expanded expression and the reply
            // becomes the curve.
            if state.plot_simplify {
                return run::start_plot_simplify(state, expanded, source);
            }
            add_classified(state, expanded, kind, source);
        }
        Err(error) => state.error(format!("Plot: {error}")),
    }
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
            add_classified(state, expanded, kind, source);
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

/// Adds the expanded target `expanded` of kind `kind` as a new curve of the plot from the source
/// entry `source` (ADR 0028 §1, §12): a parametric curve first opens its parameter-range form
/// (derive-reference §8; loop c) — nothing is added yet, the form's submit finishes the job
/// through [`PlotState::pending`] and [`open_range_form`] — and anything else is added at once
/// through [`finish_add`].
fn add_classified(state: &mut AppState, expanded: Expr, kind: CurveKind, source: Option<EntryId>) {
    if let CurveKind::Parametric { param, .. } = &kind {
        state.plot.pending = Some(PendingAdd {
            expr: expanded,
            source,
            param: param.clone(),
        });
        open_range_form(state, param);
    } else if let Some(index) = plotted_index(state, &expanded) {
        // Already plotted: `P` again makes it current instead of adding a copy, whose colour
        // would differ and whose legend entry would merge with the first (implementation-plan
        // P7.12, the owner's P7.11 live check).
        show_curve(state, index);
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
}

/// The index of the curve that plots `expr` with no parameter range, if one does.
fn plotted_index(state: &AppState, expr: &Expr) -> Option<usize> {
    state
        .session
        .curves()
        .iter()
        .position(|curve| curve.expr == *expr && curve.range.is_none())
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
    compile_kind(&kind, angle_of(state)).map_err(|error| error.to_string())?;
    Ok((expanded, kind))
}

/// The rest of `plot.add` once its curve is decided (ADR 0028 §3, §11): the curve is added and
/// becomes the current one, the pane opens Beside when it is Hidden, the selection is cleared
/// and the mode becomes Plot.
fn finish_add(state: &mut AppState, curve: Curve) {
    state.session.add_curve(curve);
    // The new curve becomes the current one (implementation-plan P7.9 loop b; ADR 0028 §11).
    show_curve(state, state.session.curves().len() - 1);
}

/// Makes the curve at `index` the current one and shows the plot: the pane opens Beside when it
/// is Hidden, the selection is cleared and the mode becomes Plot (ADR 0028 §3, §11).
fn show_curve(state: &mut AppState, index: usize) {
    state.plot.current = index;
    if state.session.pane() == PanePlace::Hidden {
        state.session.set_pane(PanePlace::Beside);
    }
    state.selection = None;
    state.mode = Mode::Plot;
    state.message = None;
}

/// Compiles every expression of `kind` over its variables in the angle unit `angle` (ADR 0028
/// §5–6), or the first compile error: an explicit curve compiles its function over its variable,
/// a parametric one both coordinates over the parameter, an implicit one its function over both
/// axes. The compiled curve is the result, as a [`Traced`].
fn compile_kind(kind: &CurveKind, angle: Angle) -> Result<Traced, PlotError> {
    match kind {
        CurveKind::Explicit { f, var } => Ok(Traced::Explicit(acas_plot::compile(
            f,
            std::slice::from_ref(var),
            angle,
        )?)),
        CurveKind::Parametric { x, y, param } => {
            let vars = std::slice::from_ref(param);
            Ok(Traced::Parametric(
                acas_plot::compile(x, vars, angle)?,
                acas_plot::compile(y, vars, angle)?,
            ))
        }
        CurveKind::Implicit { f, x, y } => {
            acas_plot::compile(f, &[x.clone(), y.clone()], angle)?;
            Ok(Traced::Implicit)
        }
    }
}

/// A curve classified and compiled in the session's angle unit (ADR 0028 §5–6).
enum Traced {
    /// `y = f(var)`, compiled over its variable.
    Explicit(Compiled),
    /// `(x(t), y(t))`, both compiled over the parameter.
    Parametric(Compiled, Compiled),
    /// `f(x, y) = 0`: not traced.
    Implicit,
}

/// The plot evaluator's angle unit of the session's angle setting (ADR 0028 §6: in degrees
/// the trigonometric arguments are converted).
fn angle_of(state: &AppState) -> Angle {
    match state.session.settings().angle_unit {
        AngleUnit::Radian => Angle::Radian,
        AngleUnit::Degree => Angle::Degree,
    }
}
