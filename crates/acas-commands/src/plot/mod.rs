//! The plot commands (ADR 0028): `P` adds the highlighted entry — or the selected part — to the
//! plot as written, with the session's definitions expanded and without the engine; the first
//! `P` opens the pane at its last visible place (Beside at first, ADR 0037) and enters Plot
//! mode. Plot mode's keys and the pane's mouse actions
//! live in [`mode`]; the forms of `plot.options` and of a parametric `plot.add` live in
//! [`forms`].

mod forms;
mod mode;

pub(crate) use forms::*;
pub(crate) use mode::*;

use acas_expr::Expr;
use acas_plot::{Angle, CurveKind, compile_curve};
use acas_session::{Curve, EntryId, PanePlace};

use crate::effect::Effect;
use crate::env::env_from;
use crate::select;
use crate::spec::Mode;
use crate::state::AppState;
use crate::update::{highlighted_expr_ref, refuse_if_busy};

/// The plot pane's interaction state (ADR 0028 §11, §13): the cross, the pane's size in pixels,
/// trace and the current curve. Not saved, not undone.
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
    /// A parametric `plot.add` waiting for its range form's submit (ADR 0028 §12): the curve to
    /// add, with no range yet.
    pub(crate) pending: Option<Curve>,
}

impl Default for PlotState {
    /// The cross at `(1, 1)` (Derive), a 600 × 400 px pane until the app reports its size, no
    /// trace, the first curve, no pending add.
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

/// `Run(id)` for the plot commands and `view.plot_pane`: applies `id` and returns its effects
/// when it is one of them, else `None` — not a plot id (ADR 0028 §1–3, §10–13).
pub(crate) fn run(state: &mut AppState, id: &str) -> Option<Vec<Effect>> {
    match id {
        "plot.add" => return Some(add(state)),
        "plot.options" => options(state),
        "plot.exit" => exit(state),
        "plot.clear" => clear(state),
        "view.plot_pane" => toggle_pane(state),
        "view.plot_pane_location" => switch_pane_location(state),
        "plot.cross_left" => move_cross(state, Dir::Left, 1),
        "plot.cross_right" => move_cross(state, Dir::Right, 1),
        "plot.cross_up" => move_cross(state, Dir::Up, 1),
        "plot.cross_down" => move_cross(state, Dir::Down, 1),
        "plot.cross_left_far" => move_cross(state, Dir::Left, 10),
        "plot.cross_right_far" => move_cross(state, Dir::Right, 10),
        "plot.cross_up_far" => move_cross(state, Dir::Up, 10),
        "plot.cross_down_far" => move_cross(state, Dir::Down, 10),
        "plot.zoom_in" => zoom(state, Axes::Both, 0.5),
        "plot.zoom_out" => zoom(state, Axes::Both, 2.0),
        "plot.zoom_in_y" => zoom(state, Axes::Y, 0.5),
        "plot.zoom_out_y" => zoom(state, Axes::Y, 2.0),
        "plot.zoom_in_x" => zoom(state, Axes::X, 0.5),
        "plot.zoom_out_x" => zoom(state, Axes::X, 2.0),
        "plot.center" => center(state),
        "plot.reset" => reset(state),
        "plot.trace" => trace(state),
        "plot.next_curve" => next_curve(state),
        "plot.delete_curve" => delete_curve(state),
        _ => return None,
    }
    Some(Vec::new())
}

/// `plot.add` (P; the Plot menu's Plot selection): the highlighted entry's expression — the
/// selected part in Select mode, the whole entry otherwise ([`select::command_target`]) — as a
/// new curve of the plot, then Plot mode with the selection cleared. The curve is the target
/// with the definitions expanded, classified and compiled as acas-plot says (ADR 0028 §1, §5–6);
/// anything that cannot be plotted is refused with `Plot: <reason>` and nothing changes — no
/// curve, no pane, no mode. The pane opens where it was last visible when it is Hidden, Beside
/// at first (§3; ADR 0037). A parametric curve
/// first opens its parameter-range form (§12) and is added on the form's submit. Plotting needs
/// no engine, so it is not refused while a job runs — unless `Preferences::simplify_first` is on:
/// then `P` is refused with the busy message while a job runs, and otherwise sends ONE Simplify
/// job on the expanded expression; the job's reply becomes the curve (see [`add_simplified`]).
/// Returns the job's one [`Effect::RunEngine`], or no effects.
pub(crate) fn add(state: &mut AppState) -> Vec<Effect> {
    if state.prefs.simplify_first && refuse_if_busy(state) {
        return Vec::new();
    }
    let Some(expr) = highlighted_expr_ref(state) else {
        return Vec::new();
    };
    let source = state.highlight;
    let (target, _) = select::command_target(expr, state.selection.as_ref());
    match classify_target(state, &target) {
        Ok((expanded, kind)) => {
            if state.prefs.simplify_first {
                return crate::run::start_plot_simplify(state, expanded, source);
            }
            add_classified(state, expanded, kind, source);
        }
        Err(error) => state.error(format!("Plot: {error}")),
    }
    Vec::new()
}

/// The reply of a `plot.add` simplify-first job (ADR 0028 §1): the engine's first result `expr`
/// is expanded, classified and compiled again, exactly as [`add`] does with its target, and added
/// as the curve of the source entry `source` — a parametric result through its range form. A
/// result that cannot be plotted is refused with `Plot: <reason>` and nothing changes. The
/// engine's `note`, when there is one, is shown once the curve is decided.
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

/// `plot.exit` (Esc in Plot mode): back to the algebra window; the pane and the curves stay, the
/// trace ends (ADR 0028 §3, §13).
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

/// `view.plot_pane` (F6; View ▸ Show/hide plot pane): toggles the pane Hidden ↔ the place it
/// was last visible at, Beside at first (ADR 0037); hiding while the app is in Plot mode
/// leaves it — there is no pane to plot on. Showing the pane does not change the mode.
pub(crate) fn toggle_pane(state: &mut AppState) {
    if state.session.pane() == PanePlace::Hidden {
        let place = state.session.last_pane();
        state.session.set_pane(place);
    } else {
        state.session.set_pane(PanePlace::Hidden);
        if state.mode == Mode::Plot {
            state.mode = Mode::Home;
        }
    }
}

/// `view.plot_pane_location` (View ▸ Plot pane location): switches a shown pane Beside ↔ Under
/// (ADR 0037); from Hidden it shows the pane Beside. It never hides the pane.
pub(crate) fn switch_pane_location(state: &mut AppState) {
    let next = match state.session.pane() {
        PanePlace::Beside => PanePlace::Under,
        PanePlace::Under | PanePlace::Hidden => PanePlace::Beside,
    };
    state.session.set_pane(next);
}

/// Adds the expanded target `expanded` of kind `kind` as a new curve of the plot from the source
/// entry `source` (ADR 0028 §1, §12): a parametric curve first opens its parameter-range form —
/// nothing is added yet, the form's submit finishes the job through [`PlotState::pending`] and
/// [`open_range_form`] — and anything else goes through [`finish_add`], which adds the curve or
/// makes an already plotted one current.
fn add_classified(state: &mut AppState, expanded: Expr, kind: CurveKind, source: Option<EntryId>) {
    if let CurveKind::Parametric { param, .. } = &kind {
        state.plot.pending = Some(Curve {
            expr: expanded,
            source,
            range: None,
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
}

/// The index of the curve that plots `expr` with the parameter range `range` — `None` for no
/// range — if one does (implementation-plan P9.7, Phase 7 simplify review).
fn plotted_index(state: &AppState, expr: &Expr, range: Option<&(Expr, Expr)>) -> Option<usize> {
    state
        .session
        .curves()
        .iter()
        .position(|curve| curve.expr == *expr && curve.range.as_ref() == range)
}

/// The target `target` with the session's definitions expanded and classified with
/// [`acas_plot::classify`], validated by compiling every expression of the kind with
/// [`compile_curve`] in the session's angle unit (ADR 0028 §1, §5–6) — or the first failure's
/// message, for `Plot: <reason>` on the status line.
fn classify_target(state: &AppState, target: &Expr) -> Result<(Expr, CurveKind), String> {
    let expanded = env_from(state.session.definitions())
        .expand(target)
        .map_err(|error| error.to_string())?;
    let kind = acas_plot::classify(&expanded).map_err(|error| error.to_string())?;
    compile_curve(&kind, angle(state)).map_err(|error| error.to_string())?;
    Ok((expanded, kind))
}

/// The rest of `plot.add` once its curve is decided (ADR 0028 §3, §11): a curve already plotted
/// with the same expression and range is made current instead of added again — a copy would get
/// another colour and merge with the first in the legend (implementation-plan P9.7, Phase 7
/// simplify review) — and otherwise the curve is added and becomes the current one, the pane
/// opens Beside when it is Hidden, the selection is cleared and the mode becomes Plot.
fn finish_add(state: &mut AppState, curve: Curve) {
    if let Some(index) = plotted_index(state, &curve.expr, curve.range.as_ref()) {
        show_curve(state, index);
        return;
    }
    state.session.add_curve(curve);
    show_curve(state, state.session.curves().len() - 1);
}

/// Makes the curve at `index` the current one and shows the plot: the pane opens where it was
/// last visible when it is Hidden, Beside at first (ADR 0037), the selection is cleared and
/// the mode becomes Plot (ADR 0028 §3, §11).
fn show_curve(state: &mut AppState, index: usize) {
    state.plot.current = index;
    if state.session.pane() == PanePlace::Hidden {
        let place = state.session.last_pane();
        state.session.set_pane(place);
    }
    state.selection = None;
    state.mode = Mode::Plot;
    state.message = None;
}

/// The plot evaluator's angle unit of the session's angle setting (ADR 0028 §6).
fn angle(state: &AppState) -> Angle {
    crate::settings::plot_angle(state.session.settings().angle_unit)
}
