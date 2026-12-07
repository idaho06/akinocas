//! The plot commands (implementation-plan P7.9 loop a; ADR 0028 §1–3, §5, §7): `P` adds the
//! highlighted entry — or the selected part — to the plot as written, with the session's
//! definitions expanded and without the engine; the first `P` opens the pane Beside and enters
//! Plot mode; `Esc` leaves Plot mode; the pane's place cycles; Clear plot removes every curve.

use acas_expr::Expr;
use acas_expr::build::{neg, sym};
use acas_plot::{Angle, CurveKind, PlotError};
use acas_session::{AngleUnit, Curve, EntryId, PanePlace};

use crate::env::env_from;
use crate::select;
use crate::spec::Mode;
use crate::state::AppState;
use crate::update::highlighted_expr_ref;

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
    if state.session.pane() == PanePlace::Hidden {
        state.session.set_pane(PanePlace::Beside);
    }
    state.selection = None;
    state.mode = Mode::Plot;
    state.message = None;
}

/// `plot.exit` (Esc in Plot mode): back to the algebra window; the pane and the curves stay
/// (ADR 0028 §3).
pub(crate) fn exit(state: &mut AppState) {
    state.mode = Mode::Home;
}

/// `plot.clear` (the Plot menu's Clear plot): removes every curve, undoably (ADR 0028 §7); the
/// pane and the mode stay.
pub(crate) fn clear(state: &mut AppState) {
    state.session.clear_curves();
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
