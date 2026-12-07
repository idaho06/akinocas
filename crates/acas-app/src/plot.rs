//! The plot pane (implementation-plan P7.10; ADR 0028 §3, §4, §10, §11, §14; spike S7): a side
//! panel — `Panel::right` when the session's pane is Beside, `Panel::bottom` when Under, nothing
//! when Hidden — declared before the CentralPanel. It draws the session's curves with
//! `egui_plot` 0.39, whose own input is turned off: the bounds come from the session's plot view
//! every frame, and the mouse goes through the P7.9 loop b actions (`PlotResized`, `PlotPan`,
//! `PlotZoomAt`, `PlotSetCross`), collected while drawing and returned for the caller to dispatch
//! after the panels, as the form panel's are (P6.2c). The sampled polylines are cached by (the
//! curves with their ranges, the view's ranges, the pane's pixel size, the angle unit), so a
//! repaint that changes nothing samples nothing and a zoom samples again; the counter of the
//! sampled curves is [`PlotPane::samples`], like [`crate::app::AkinoApp::layouts`] for P6.9.

use std::f64::consts::PI;

use acas_commands::{Action, AppState};
use acas_expr::{Expr, print_canonical};
use acas_plot::{
    Angle, CurveKind, View, classify, compile, sample_explicit, sample_implicit, sample_parametric,
};
use acas_session::{AngleUnit, Curve, PanePlace, Session};
use eframe::egui;
use egui_plot::{
    HLine, Legend, Line, Plot, PlotBounds, PlotPoint, PlotPoints, PlotResponse, VLine,
};

/// The pane's pixel size before the first frame reports its own: the command layer's default
/// (implementation-plan P7.9 loop b).
const DEFAULT_PANE: (u32, u32) = (600, 400);

/// The fraction of the window the pane takes by default: half of it (ADR 0028 §3).
const PANE_FRACTION: f32 = 0.5;

/// The fixed curve palette, in curve order (ADR 0028 §4: the options form has no colours).
const PALETTE: [egui::Color32; 7] = [
    egui::Color32::from_rgb(0x42, 0x79, 0xE0), // blue
    egui::Color32::from_rgb(0xE0, 0x51, 0x2E), // red
    egui::Color32::from_rgb(0x2C, 0xA0, 0x2C), // green
    egui::Color32::from_rgb(0x94, 0x6B, 0xC8), // purple
    egui::Color32::from_rgb(0xE0, 0x9F, 0x3E), // orange
    egui::Color32::from_rgb(0x00, 0x9E, 0xD0), // cyan
    egui::Color32::from_rgb(0xD5, 0x5E, 0x00), // vermillion
];

/// The plot pane's app-side state: the data rect as last drawn (for
/// [`crate::app::AkinoApp::plot_rect`]) and the sample cache with its counter (for
/// [`crate::app::AkinoApp::samples`]).
pub(crate) struct PlotPane {
    /// The plot's data area (the frame inside the axes) in screen points, as last drawn; `None`
    /// while the pane is hidden.
    frame: Option<egui::Rect>,
    /// The sample cache, once the pane was drawn.
    cache: Option<SampleCache>,
    /// How many curves were sampled since the app started.
    samples: u64,
    /// The bounds egui_plot drew last frame and the view they were drawn for. With the aspect
    /// lock egui_plot widens one axis of the view (spike S7), so the curves are sampled across
    /// these bounds, not only the view's (implementation-plan P7.10).
    drawn: Option<(Bounds, Bounds)>,
}

/// A view's ranges `(x, y)`.
type Bounds = ((f64, f64), (f64, f64));

impl PlotPane {
    /// A pane with nothing drawn yet.
    pub(crate) fn new() -> Self {
        Self {
            frame: None,
            cache: None,
            samples: 0,
            drawn: None,
        }
    }

    /// The plot's data area in screen points, as last drawn; `None` while the pane is hidden.
    pub(crate) fn frame(&self) -> Option<egui::Rect> {
        self.frame
    }

    /// How many curves were sampled since the app started.
    pub(crate) fn samples(&self) -> u64 {
        self.samples
    }
}

/// The sample cache: the key it was sampled with and the sampled curves.
struct SampleCache {
    /// The key the curves were sampled with.
    key: CacheKey,
    /// The sampled curves, in the session's order.
    curves: Vec<CachedCurve>,
}

/// The cached sampling of one curve: its legend name and its polylines as plot points.
struct CachedCurve {
    /// The legend name: `#n: <canonical text>`, or just the canonical text.
    name: String,
    /// The curve's polylines.
    polylines: Vec<Vec<PlotPoint>>,
}

/// The sample cache's key (implementation-plan P7.10): everything the samplers see — the curves
/// with their ranges, the view's ranges, the pane's pixel size and the angle unit.
#[derive(PartialEq)]
struct CacheKey {
    /// The session's curves.
    curves: Vec<Curve>,
    /// The view's horizontal range.
    x: (f64, f64),
    /// The view's vertical range.
    y: (f64, f64),
    /// The pane's pixel size.
    pane: (u32, u32),
    /// The session's angle unit.
    angle: AngleUnit,
}

impl CacheKey {
    /// The key of `state`'s curves sampled for a pane of `pane` pixels, across `drawn`: the
    /// bounds egui_plot drew last frame for the current view, else the view's own ranges.
    fn new(state: &AppState, pane: (u32, u32), drawn: Option<(Bounds, Bounds)>) -> Self {
        let view = state.session.plot_view();
        let (x, y) = match drawn {
            Some((for_view, bounds)) if for_view == (view.x, view.y) => bounds,
            _ => (view.x, view.y),
        };
        Self {
            curves: state.session.curves().to_vec(),
            x,
            y,
            pane,
            angle: state.session.settings().angle_unit,
        }
    }
}

/// Draws the plot pane into `ui` — right of the entry list when the session's pane is Beside,
/// below it when Under, nothing when Hidden — and returns the actions the frame's mouse
/// collected, for the caller to dispatch after the panels. The pane is declared before the
/// CentralPanel, so the entry list takes what is left.
pub(crate) fn show(state: &AppState, pane: &mut PlotPane, ui: &mut egui::Ui) -> Vec<Action> {
    let screen = ui.ctx().content_rect();
    match state.session.pane() {
        PanePlace::Hidden => {
            pane.frame = None;
            Vec::new()
        }
        // Distinct ids for the two placements, so each keeps its own persisted size (egui keys a
        // panel's persisted size by its id alone, whatever its side).
        PanePlace::Beside => {
            egui::Panel::right("plot_beside")
                .default_size(screen.width() * PANE_FRACTION)
                .show(ui, |ui| draw(state, pane, ui))
                .inner
        }
        PanePlace::Under => {
            egui::Panel::bottom("plot_under")
                .default_size(screen.height() * PANE_FRACTION)
                .show(ui, |ui| draw(state, pane, ui))
                .inner
        }
    }
}

/// Draws the plot into the pane's `ui` (spike S7): the bounds from the session's plot view, set
/// every frame; the grid and the aspect lock from the view; one `Line` per cached polyline,
/// coloured from the fixed palette in curve order, all of a curve under its one legend name; the
/// cross as an unnamed `VLine` + `HLine`, so it stays out of the legend. Records the data rect for
/// [`PlotPane::frame`] and reports its pixel size when it changed. Returns the mouse actions.
fn draw(state: &AppState, pane: &mut PlotPane, ui: &mut egui::Ui) -> Vec<Action> {
    let view = *state.session.plot_view();
    let curves = sampled(pane, state);
    let mut plot = Plot::new("plot")
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        // Our own cross, not egui_plot's hover crosshair lines (ADR 0028 §10).
        .show_x(false)
        .show_y(false)
        .show_grid(view.grid)
        .legend(Legend::default());
    if view.lock_aspect {
        plot = plot.data_aspect(1.0);
    }
    // The cross's colour, read before the closure borrows `ui` mutably.
    let cross = ui.visuals().weak_text_color();
    // The active-pane border: in Plot mode the plot has the keys (implementation-plan P7.12,
    // the owner's P7.11 live check).
    let area = ui.max_rect();
    let border = egui::Stroke::new(2.0, ui.visuals().selection.bg_fill);
    let response = plot.show(ui, |plot_ui| {
        plot_ui.set_plot_bounds(PlotBounds::from_min_max(
            [view.x.0, view.y.0],
            [view.x.1, view.y.1],
        ));
        for (i, curve) in curves.iter().enumerate() {
            let color = PALETTE[i % PALETTE.len()];
            for points in &curve.polylines {
                plot_ui.line(
                    // `allow_band(false)`: a band shape would not be a `Shape::Path`, and the
                    // adaptive sampler's refined points are closer than a pixel near a vertex.
                    Line::new(curve.name.clone(), PlotPoints::from(points.as_slice()))
                        .allow_band(false)
                        .color(color),
                );
            }
        }
        // The cross: unnamed, so the legend lists the curves only (ADR 0028 §14).
        let [cx, cy] = state.plot.cross;
        plot_ui.vline(VLine::new("", cx).color(cross));
        plot_ui.hline(HLine::new("", cy).color(cross));
    });
    let frame = *response.transform.frame();
    pane.frame = Some(frame);
    if state.mode == acas_commands::Mode::Plot {
        ui.painter()
            .rect_stroke(area, 0.0, border, egui::StrokeKind::Inside);
    }
    let b = response.transform.bounds();
    let drawn = ((b.min()[0], b.max()[0]), (b.min()[1], b.max()[1]));
    let record = ((view.x, view.y), drawn);
    if pane.drawn != Some(record) {
        // The curves are sampled across what was drawn on the next frame (aspect lock).
        pane.drawn = Some(record);
        ui.ctx().request_repaint();
    }
    let mut actions = Vec::new();
    let (width, height) = pixel_size(frame);
    if (width, height) != state.plot.pane {
        actions.push(Action::PlotResized { width, height });
    }
    actions.extend(mouse(&response, ui));
    actions
}

/// The plot's mouse actions of this frame, each only while the pointer is over the plot
/// (ADR 0028 §10): a drag pans the view by the data delta — dragging right moves the view left — a
/// wheel notch zooms at the pointer's data position (one notch is one step, read from the raw
/// `MouseWheel` events, not egui's smoothed scroll delta), a click places the cross.
fn mouse(response: &PlotResponse<()>, ui: &egui::Ui) -> Vec<Action> {
    let mut actions = Vec::new();
    let plot_response = &response.response;
    let transform = &response.transform;
    if plot_response.dragged() {
        let delta = plot_response.drag_delta();
        if delta != egui::Vec2::ZERO {
            let dvalue_dpos = transform.dvalue_dpos();
            actions.push(Action::PlotPan {
                dx: -f64::from(delta.x) * dvalue_dpos[0],
                dy: -f64::from(delta.y) * dvalue_dpos[1],
            });
        }
    }
    // The pointer's data position, for the wheel zoom and the click alike.
    let pointer = plot_response
        .interact_pointer_pos()
        .map(|pos| transform.value_from_position(pos));
    if plot_response.hovered() {
        let wheel: f32 = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum()
        });
        if wheel != 0.0
            && let Some(point) = pointer
        {
            let factor = if wheel > 0.0 { 0.5 } else { 2.0 };
            actions.push(Action::PlotZoomAt {
                x: point.x,
                y: point.y,
                factor,
            });
        }
    }
    if plot_response.clicked()
        && let Some(point) = pointer
    {
        actions.push(Action::PlotSetCross {
            x: point.x,
            y: point.y,
        });
    }
    actions
}

/// The pane's pixel size the samplers use: the data rect's size as last drawn, or the default
/// 600 × 400 before the first frame (implementation-plan P7.9 loop b).
fn pane_size(pane: &PlotPane) -> (u32, u32) {
    pane.frame.map_or(DEFAULT_PANE, pixel_size)
}

/// The rect's size in whole pixels.
fn pixel_size(rect: egui::Rect) -> (u32, u32) {
    (rect.width().round() as u32, rect.height().round() as u32)
}

/// The session's curves sampled for the current pane size, cached by the key: a frame whose key
/// matches the cache's samples nothing, any change — a zoom, a resize, another curve, another
/// angle unit — samples again (implementation-plan P7.10).
fn sampled<'a>(pane: &'a mut PlotPane, state: &AppState) -> &'a [CachedCurve] {
    let key = CacheKey::new(state, pane_size(pane), pane.drawn);
    if !matches!(&pane.cache, Some(cache) if cache.key == key) {
        resample(pane, state, key);
    }
    pane.cache.as_ref().map_or(&[], |cache| &cache.curves)
}

/// Samples every curve of `state` into `pane`'s cache under `key`, whose view, pixel size and
/// angle unit the samplers use, counting each sampled curve in [`PlotPane::samples`]. A curve
/// that fails to classify or compile is skipped silently (ADR 0028 §5–6).
fn resample(pane: &mut PlotPane, state: &AppState, key: CacheKey) {
    let angle = angle_of(key.angle);
    let view = View { x: key.x, y: key.y };
    let px = key.pane;
    let mut curves = Vec::with_capacity(state.session.curves().len());
    for curve in state.session.curves() {
        let Some(polylines) = sample(curve, angle, &view, px) else {
            continue;
        };
        pane.samples += 1;
        curves.push(CachedCurve {
            name: legend_name(&state.session, curve),
            polylines,
        });
    }
    pane.cache = Some(SampleCache { key, curves });
}

/// One curve sampled into polylines of plot points for a pane of `px` pixels showing `view`, when
/// it classifies and compiles (ADR 0028 §5–6); `None` when it cannot be plotted.
fn sample(curve: &Curve, angle: Angle, view: &View, px: (u32, u32)) -> Option<Vec<Vec<PlotPoint>>> {
    let polylines = match classify(&curve.expr).ok()? {
        CurveKind::Explicit { f, var } => {
            let f = compile(&f, std::slice::from_ref(&var), angle).ok()?;
            sample_explicit(&f, view, px)
        }
        CurveKind::Parametric { x, y, param } => {
            let vars = std::slice::from_ref(&param);
            let x = compile(&x, vars, angle).ok()?;
            let y = compile(&y, vars, angle).ok()?;
            sample_parametric(&x, &y, param_range(curve, angle), view, px)
        }
        CurveKind::Implicit { f, x, y } => {
            let f = compile(&f, &[x.clone(), y.clone()], angle).ok()?;
            sample_implicit(&f, view, px)
        }
    };
    Some(
        polylines
            .into_iter()
            .map(|polyline| {
                polyline
                    .into_iter()
                    .map(PlotPoint::from)
                    .collect::<Vec<_>>()
            })
            .collect(),
    )
}

/// A parametric curve's parameter range: its two range expressions each compiled with no variables
/// and evaluated (`compile(expr, &[], angle)?.eval(&[])`), defaulting to −π..π when the range is
/// absent or a side does not evaluate (ADR 0028 §13).
fn param_range(curve: &Curve, angle: Angle) -> (f64, f64) {
    curve.range.as_ref().map_or((-PI, PI), |(lo, hi)| {
        (const_value(lo, angle, -PI), const_value(hi, angle, PI))
    })
}

/// `expr` compiled with no variables and evaluated at none, or `fallback` when that fails or is
/// not finite.
fn const_value(expr: &Expr, angle: Angle, fallback: f64) -> f64 {
    compile(expr, &[], angle)
        .ok()
        .map(|c| c.eval(&[]))
        .filter(|value| value.is_finite())
        .unwrap_or(fallback)
}

/// The curve's legend name: `#n: <canonical text>` with `n` the source entry's position, or just
/// the canonical text when the curve came from no entry (ADR 0028 §2, §14).
fn legend_name(session: &Session, curve: &Curve) -> String {
    let text = print_canonical(&curve.expr);
    match curve.source.and_then(|id| session.position_of(id)) {
        Some(n) => format!("#{n}: {text}"),
        None => text,
    }
}

/// The plot evaluator's angle unit of the session's angle setting (ADR 0028 §6).
fn angle_of(unit: AngleUnit) -> Angle {
    match unit {
        AngleUnit::Radian => Angle::Radian,
        AngleUnit::Degree => Angle::Degree,
    }
}
