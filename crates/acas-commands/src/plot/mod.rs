//! The plot commands: `P` adds the highlighted entry — or the selected part — to the plot, with
//! the definitions above it expanded; it takes the expression as written and needs the engine
//! only for one that cannot be plotted so. The first `P` opens the pane at its last visible
//! place and enters Plot mode. Plot mode's keys and the pane's mouse actions live in `mode`; the
//! forms of `plot.options` and of a parametric `plot.add` live in `forms`.

mod forms;
mod mode;

pub(crate) use forms::*;
pub(crate) use mode::*;

use acas_engine::{Assumption, Env, VarDomain};
use acas_expr::{Expr, Head, Name, build, free_variables, print_canonical};
use acas_plot::{Angle, CompiledCurve, CurveKind, compile_curve, restrict};
use acas_session::{Curve, EntryId, PanePlace};

use crate::effect::Effect;
use crate::form;
use crate::run::Scope;
use crate::select;
use crate::spec::Mode;
use crate::state::AppState;
use crate::update::{enter_base_mode, highlighted_expr_ref, refuse_if_busy};

/// The plot pane's interaction state: the cross, the pane's size in pixels,
/// trace and the current curve. Not saved, not undone.
#[derive(Clone, Debug, PartialEq)]
pub struct PlotState {
    /// The cross in data coordinates; `(1, 1)` at first.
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
    /// The curves a parametric `plot.add` is waiting to add on its range form's submit — every
    /// target of the `P`, parametric or not; empty when no range form is open.
    pub(crate) pending: Vec<Curve>,
    /// The curves of a parametric plot answer waiting for the open form to close, and the
    /// first parameter for the range form.
    pub(crate) queued: Option<(Vec<Curve>, Name)>,
}

impl Default for PlotState {
    /// The cross at `(1, 1)`, a 600 × 400 px pane until the app reports its size, no
    /// trace, the first curve, no pending add, no queued plot answer.
    fn default() -> Self {
        Self {
            cross: [1.0, 1.0],
            pane: (600, 400),
            trace: false,
            current: 0,
            trace_t: 0.0,
            pending: Vec::new(),
            queued: None,
        }
    }
}

/// `Run(id)` for the plot commands and `view.plot_pane`: applies `id` and returns its effects
/// when it is one of them, else `None` — not a plot id.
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
/// selected part in Select mode, the whole entry otherwise ([`select::command_target`]) — as
/// one or more curves of the plot: the target with the definitions above the entry expanded,
/// split into every expression to plot by [`acas_plot::plot_targets`] (a `vector(…)` family, a
/// point set, a list), each classified and compiled as acas-plot says. Each curve carries the
/// bounds the declarations above the entry give its own variables as its [`Curve::domain`],
/// which cut it where they fail. A target whose
/// definitions cannot be expanded is refused with `Plot: <reason>` and nothing changes — no
/// curve, no pane, no mode.
/// The pane opens where it was last visible when it is Hidden, Beside at first. When any target
/// is parametric, ALL the curves first wait for the range form of the first parametric target's
/// parameter — nothing is added yet — which opens at once, or once an open form closes (see
/// [`add_targets`]); the form's submit adds them.
/// An expanded expression that cannot be plotted, such as `diff(x^2, x)`, and every expression
/// when `Preferences::simplify_first` is on, goes to the engine in ONE Simplify job, whose reply
/// becomes the curve(s) (see [`add_simplified`]); while a job runs that is refused with the busy
/// message. Plotting as written needs no engine, so it is not refused. Returns the job's one
/// [`Effect::RunEngine`], the effects of the mode change into Plot mode (a playing demo stopped
/// on the way), or no effects.
pub(crate) fn add(state: &mut AppState) -> Vec<Effect> {
    let Some(expr) = highlighted_expr_ref(state) else {
        return Vec::new();
    };
    let source = state.highlight;
    let (target, _) = select::command_target(expr, state.selection.as_ref());
    let scope = Scope::of(&state.session, source);
    let expanded = match expand(&scope.env, &target) {
        Ok(expanded) => expanded,
        Err(error) => {
            state.error(format!("Plot: {error}"));
            return Vec::new();
        }
    };
    if !state.prefs.simplify_first
        && let Ok(targets) = plot_targets_of(state, &expanded)
    {
        return add_targets(state, targets, source, &scope);
    }
    if refuse_if_busy(state) {
        return Vec::new();
    }
    crate::run::start_plot_simplify(state, expanded, source, scope)
}

/// The reply of a `plot.add` Simplify job: the engine's first result `expr` is expanded with
/// the definitions of the job's `scope` — the ones `plot.add` started with — split, classified
/// and compiled as [`add`] does with its target, domain included, and added as the source entry
/// `source`'s curves — a parametric result
/// through its range form. A result that cannot be plotted is refused with `Plot: <reason>`
/// and nothing changes. The engine's
/// `note` or `warning`, when there is one, is shown once the curves are decided — the warning as
/// a warning, winning over the note (see [`AppState::show_engine_note`]). A job's reply finds
/// no pending job (it is already taken out), so the demo stop on the way into Plot mode
/// cancels nothing and gives no effects to return.
pub(crate) fn add_simplified(
    state: &mut AppState,
    expr: Expr,
    scope: &Scope,
    source: Option<EntryId>,
    note: Option<String>,
    warning: Option<String>,
) {
    match expand(&scope.env, &expr).and_then(|expanded| plot_targets_of(state, &expanded)) {
        Ok(targets) => {
            let _ = add_targets(state, targets, source, scope);
            state.show_engine_note(note, warning);
        }
        Err(error) => state.error(format!("Plot: {error}")),
    }
}

/// `form.cancel` (Esc): closes the open form back to the mode it was opened from and drops a
/// pending `plot.add`'s curves — Esc plots nothing.
pub(crate) fn cancel_form(state: &mut AppState) {
    state.plot.pending.clear();
    form::cancel(state);
}

/// `plot.exit` (Esc in Plot mode): back to the algebra window; the pane and the curves stay, the
/// trace ends.
pub(crate) fn exit(state: &mut AppState) {
    state.plot.trace = false;
    state.mode = Mode::Home;
}

/// `plot.clear` (the Plot menu's Clear plot): removes every curve, undoably; the
/// pane and the mode stay; the current curve goes back to 0 and the trace ends.
pub(crate) fn clear(state: &mut AppState) {
    state.session.clear_curves();
    state.plot.current = 0;
    state.plot.trace = false;
}

/// `view.plot_pane` (F6; View ▸ Show/hide plot pane): toggles the pane Hidden ↔ the place it
/// was last visible at, Beside at first; hiding while the app is in Plot mode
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
///; from Hidden it shows the pane Beside. It never hides the pane.
pub(crate) fn switch_pane_location(state: &mut AppState) {
    let next = match state.session.pane() {
        PanePlace::Beside => PanePlace::Under,
        PanePlace::Under | PanePlace::Hidden => PanePlace::Beside,
    };
    state.session.set_pane(next);
}

/// Adds the validated plot `targets` — each an expression and its kind — of one `plot.add` as
/// curves from the source entry `source`, each carrying the domain [`domain_of`] reads from the
/// `scope` the command started with: when any target is parametric, ALL of them wait —
/// nothing is added yet — for the range form of the first parametric target's parameter, its
/// submit finishing them through [`submit_range`]. With no form open the curves go to
/// [`PlotState::pending`] and the range form opens at once; with a form open they go to
/// [`PlotState::queued`] instead, the open form is left untouched with a message saying the
/// range form opens when it closes, and [`open_queued`] opens it once no form is open.
/// Without a parametric target the curves are added at once through [`finish_add`]. Returns
/// the effects of the mode change into Plot mode.
fn add_targets(
    state: &mut AppState,
    targets: Vec<(Expr, CurveKind)>,
    source: Option<EntryId>,
    scope: &Scope,
) -> Vec<Effect> {
    let first_param = targets.iter().find_map(|(_, kind)| match kind {
        CurveKind::Parametric { param, .. } => Some(param.clone()),
        _ => None,
    });
    let curves = targets
        .into_iter()
        .map(|(expr, kind)| Curve {
            domain: domain_of(&expr, &kind, &scope.assumptions),
            expr,
            source,
            range: None,
            discrete: None,
        })
        .collect::<Vec<_>>();
    if let Some(param) = first_param {
        if state.form.is_some() {
            state.plot.queued = Some((curves, param));
            state.info("Plot: the range form opens when this form closes");
        } else {
            state.plot.pending = curves;
            open_range_form(state, &param);
        }
        Vec::new()
    } else {
        finish_add(state, curves)
    }
}

/// Opens the range form of a queued parametric plot answer: when [`PlotState::queued`] holds
/// curves, no form is open and the mode is Home, Plot or Demo, the curves move to
/// [`PlotState::pending`] and the range form opens for the queued parameter, its submit
/// finishing them through [`submit_range`]; in any other case nothing happens.
pub(crate) fn open_queued(state: &mut AppState) {
    if state.form.is_some() || !matches!(state.mode, Mode::Home | Mode::Plot | Mode::Demo) {
        return;
    }
    let Some((curves, param)) = state.plot.queued.take() else {
        return;
    };
    state.plot.pending = curves;
    open_range_form(state, &param);
}

/// The index of the plotted curve that is exactly `curve` — same expression, parameter range,
/// point count and domain — if there is one.
fn plotted_index(state: &AppState, curve: &Curve) -> Option<usize> {
    state.session.curves().iter().position(|c| {
        c.expr == curve.expr
            && c.range == curve.range
            && c.discrete == curve.discrete
            && c.domain == curve.domain
    })
}

/// The domain of the curve `expr`, of kind `kind`, from the assumption texts `assumptions`
/// (`x > 0`, `n integer`): the bounds of its own variables — an explicit curve's `var` and the
/// `y` of `y = f(x)`, a parametric curve's `param`, an implicit curve's `x` and `y` — as
/// relation nodes, in the
/// order of the assumptions. `real`, `integer` and `complex` give no bound, and so does an
/// assumption of any other variable; a text that does not parse is skipped.
pub(crate) fn domain_of(expr: &Expr, kind: &CurveKind, assumptions: &[String]) -> Vec<Expr> {
    let mut own = free_variables(expr);
    match kind {
        CurveKind::Explicit { var, .. } => own.extend([var.clone()]),
        CurveKind::Parametric { param, .. } => own.extend([param.clone()]),
        CurveKind::Implicit { x, y, .. } => own.extend([x.clone(), y.clone()]),
        CurveKind::Points { .. } => {}
    }
    let mut domain = Vec::new();
    for text in assumptions {
        let Ok(assumption) = Assumption::parse(text) else {
            continue;
        };
        if !own.contains(&assumption.var) {
            continue;
        }
        let var = Expr::Sym(assumption.var);
        let zero = build::int(0);
        let relation = match assumption.domain {
            VarDomain::Positive => build::node(Head::Gt, vec![var, zero]),
            VarDomain::NonNegative => build::node(Head::Ge, vec![var, zero]),
            VarDomain::Negative => build::node(Head::Lt, vec![var, zero]),
            VarDomain::NonPositive => build::node(Head::Le, vec![var, zero]),
            VarDomain::Above { bound, closed } => {
                build::node(if closed { Head::Ge } else { Head::Gt }, vec![var, bound])
            }
            VarDomain::Below { bound, closed } => {
                build::node(if closed { Head::Le } else { Head::Lt }, vec![var, bound])
            }
            VarDomain::Real | VarDomain::Integer | VarDomain::Complex => continue,
        };
        domain.push(relation);
    }
    domain
}

/// A curve's `name` with its domain: each relation's canonical text appended, comma-separated
/// — `x^3, x > 0` —, the name unchanged when the domain is empty. The plot pane's legend and
/// an MCP picture's label share it, so both name a restricted curve the same way.
pub fn with_domain(name: String, domain: &[Expr]) -> String {
    let mut named = name;
    for relation in domain {
        named.push_str(", ");
        named.push_str(&print_canonical(relation));
    }
    named
}

/// `target` with the definitions of `env` expanded, or why it cannot be.
fn expand(env: &Env, target: &Expr) -> Result<Expr, String> {
    env.expand(target).map_err(|error| error.to_string())
}

/// The expanded expression split into every expression to plot by [`acas_plot::plot_targets`] —
/// a `vector(…)` family element, a point set, a list element, the expression itself — each
/// classified with [`acas_plot::classify`] and validated by compiling it with [`compile_curve`]
/// in the session's angle unit: the `(expression, kind)` targets, or the first failure's
/// message, for `Plot: <reason>` on the status line.
fn plot_targets_of(state: &AppState, expanded: &Expr) -> Result<Vec<(Expr, CurveKind)>, String> {
    let targets = acas_plot::plot_targets(expanded).map_err(|error| error.to_string())?;
    let mut classified = Vec::with_capacity(targets.len());
    for target in targets {
        let kind = acas_plot::classify(&target).map_err(|error| error.to_string())?;
        compile_curve(&kind, angle(state)).map_err(|error| error.to_string())?;
        classified.push((target, kind));
    }
    Ok(classified)
}

/// The rest of `plot.add` once its curves are decided: a curve already plotted — same expression,
/// range, point count and domain — is skipped, so `P` again on the same family adds nothing, the
/// rest are added with ONE [`acas_session::Session::add_curves`] call (one undo step), and the first
/// curve of the list, existing or new, becomes the current one through [`show_curve`]. Returns
/// [`show_curve`]'s effects, or none when the list is empty.
fn finish_add(state: &mut AppState, curves: Vec<Curve>) -> Vec<Effect> {
    let mut first: Option<usize> = None;
    let mut fresh = Vec::new();
    for curve in curves {
        match plotted_index(state, &curve) {
            Some(index) => first = first.or(Some(index)),
            None => {
                first = first.or(Some(state.session.curves().len() + fresh.len()));
                fresh.push(curve);
            }
        }
    }
    if !fresh.is_empty() {
        state.session.add_curves(fresh);
    }
    match first {
        Some(index) => show_curve(state, index),
        None => Vec::new(),
    }
}

/// Makes the curve at `index` the current one and shows the plot: the pane opens where it was
/// last visible when it is Hidden, Beside at first, then [`enter_plot`], and the message is
/// cleared. Returns [`enter_plot`]'s effects.
fn show_curve(state: &mut AppState, index: usize) -> Vec<Effect> {
    state.plot.current = index;
    if state.session.pane() == PanePlace::Hidden {
        let place = state.session.last_pane();
        state.session.set_pane(place);
    }
    let effects = enter_plot(state);
    state.message = None;
    effects
}

/// Enters Plot mode, stopping a playing demo first (see [`enter_base_mode`]) and dropping the
/// selection — the plot shows whole curves, not a selected part. Returns the stop's effects.
pub(crate) fn enter_plot(state: &mut AppState) -> Vec<Effect> {
    state.selection = None;
    enter_base_mode(state, Mode::Plot)
}

/// A session curve classified and compiled in `angle`: `curve.expr` classified with
/// [`acas_plot::classify`], restricted to [`Curve::domain`] with [`acas_plot::restrict`],
/// compiled with [`compile_curve`], and a discrete curve — a point count in
/// [`Curve::discrete`] — turned into that many dots. The classification or compile error's
/// message on failure.
pub(crate) fn compile_session_curve(curve: &Curve, angle: Angle) -> Result<CompiledCurve, String> {
    let kind = acas_plot::classify(&curve.expr).map_err(|error| error.to_string())?;
    let kind = restrict(kind, &curve.domain);
    let compiled = compile_curve(&kind, angle).map_err(|error| error.to_string())?;
    Ok(match curve.discrete {
        Some(n) => compiled.discrete(n),
        None => compiled,
    })
}

/// The plot evaluator's angle unit of the session's angle setting.
fn angle(state: &AppState) -> Angle {
    crate::settings::plot_angle(state.session.settings().angle_unit)
}
