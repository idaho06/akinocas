//! The plot pane: a side panel — `Panel::right` when the session's pane is Beside,
//! `Panel::bottom` when Under, nothing when Hidden — declared before the CentralPanel. It draws
//! the session's curves with `egui_plot` 0.39, whose own input is turned off: the bounds come
//! from the session's plot view every frame, and the mouse goes through our own actions
//! (`PlotResized`, `PlotPan`, `PlotZoomAt`, `PlotSetCross`), collected while drawing and returned
//! for the caller to dispatch after the panels, as the form panel's are. The compiled curves are
//! cached by (the curves, the angle unit) and the sampled polylines by (the bounds drawn, the
//! pane's pixel size), so a repaint that changes nothing samples nothing, a pan or zoom only
//! resamples, and a zoom samples again; the counter of the sampled curves is
//! [`PlotPane::samples`], like [`crate::app::AkinoApp::layouts`].

use acas_commands::plot::{compile_session_curve, with_domain};
use acas_commands::{Action, AppState, plot_angle};
use acas_expr::print_canonical;
use acas_plot::svg::{FILL_OPACITY, SvgCurve};
use acas_plot::{Angle, CompiledCurve, CurveStyle, DOT_RADIUS, Polyline, View, param_range};
use acas_session::{Curve, PanePlace, Session};
use eframe::egui;
use egui_plot::{
    HLine, Legend, Line, LineStyle, Plot, PlotBounds, PlotGeometry, PlotItem, PlotItemBase,
    PlotPoint, PlotPoints, PlotResponse, PlotTransform, PlotUi, Points, VLine,
};

/// The fraction of the window the pane takes by default: half of it — the help
/// pane takes the same fraction of it.
pub(crate) const PANE_FRACTION: f32 = 0.5;

/// The picture size of an SVG export while the pane is hidden: 800×600.
const FALLBACK_SIZE: (u32, u32) = (800, 600);

/// One curve's polylines as plot points.
type Polylines = Vec<Vec<PlotPoint>>;

/// One curve's sampled geometry as plot points: its solid polylines, its region's fill polygons
/// and its dashed boundaries.
struct SampledCurve {
    /// The curve's polylines — a region's solid boundaries.
    lines: Polylines,
    /// A region's fill polygons; empty for any other curve.
    fills: Polylines,
    /// A region's strict boundaries, drawn dashed; empty for any other curve.
    dashed: Polylines,
}

/// The plot pane's app-side state: the data rect as last drawn (for
/// [`crate::app::AkinoApp::plot_rect`]) and the caches with the sample counter (for
/// [`crate::app::AkinoApp::samples`]).
pub(crate) struct PlotPane {
    /// The plot's data area (the frame inside the axes) in screen points, as last drawn; `None`
    /// while the pane is hidden.
    frame: Option<egui::Rect>,
    /// The compiled curves, once the pane was drawn.
    compiled: Option<CompiledCache>,
    /// The sampled polylines, once the pane was drawn.
    sampled: Option<SampleCache>,
    /// How many curves were sampled since the app started.
    samples: u64,
    /// The view egui_plot drew last frame and the bounds it drew. With the aspect lock egui_plot
    /// widens one axis of the view, so the curves are sampled across these bounds, not
    /// only the view's.
    drawn: Option<(View, View)>,
}

impl PlotPane {
    /// A pane with nothing drawn yet.
    pub(crate) fn new() -> Self {
        Self {
            frame: None,
            compiled: None,
            sampled: None,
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

    /// Hides the pane: the frame becomes `None`, as while the session's pane is Hidden — the
    /// help pane takes the plot pane's place while it is open.
    pub(crate) fn hide(&mut self) {
        self.frame = None;
    }
}

/// The compiled curves, cached by the session's curves and the angle unit; a pan or zoom keeps
/// this cache and only the polylines are rebuilt.
struct CompiledCache {
    /// The session's curves the entries were compiled from.
    curves: Vec<Curve>,
    /// The angle unit they were compiled in.
    angle: Angle,
    /// The compiled entries, in the session's order.
    entries: Vec<CompiledEntry>,
}

/// One curve compiled for sampling.
struct CompiledEntry {
    /// The curve's position in the session's curve list, which picks its palette colour.
    index: usize,
    /// The compiled curve.
    curve: CompiledCurve,
    /// The parametric curve's parameter range, evaluated (ignored by the other kinds).
    range: (f64, f64),
    /// The legend name: `#n: <canonical text>`, or just the canonical text, then the domain
    /// relations, comma-separated (see [`legend_name`]).
    name: String,
}

/// The sampled polylines, cached by the view they were sampled across and the pane's pixel size.
struct SampleCache {
    /// The view the polylines were sampled across.
    view: View,
    /// The pane's pixel size they were sampled for.
    pane: (u32, u32),
    /// The sampled geometry, aligned with the compiled cache's entries.
    curves: Vec<SampledCurve>,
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

/// Draws the plot into the pane's `ui`: the bounds from the session's plot view, set
/// every frame; the grid and the aspect lock from the view; each curve as its cached geometry —
/// a region's fill polygons under its lines, a `Line` per solid polyline, a dashed `Line` per
/// strict boundary, or `Points` (dots) for a point set or a discrete curve —, coloured by the
/// curve's session position in the palette, all of a curve under its one legend name; the
/// cross as an unnamed `VLine` + `HLine`, so it stays out of the legend. Records the data rect
/// for [`PlotPane::frame`] and reports its pixel size when it changed. Returns the mouse actions.
fn draw(state: &AppState, pane: &mut PlotPane, ui: &mut egui::Ui) -> Vec<Action> {
    let session_view = *state.session.plot_view();
    let view = stored_view(state);
    // Sampled across the bounds drawn last frame for this view (the aspect lock widens one
    // axis), else across the view itself.
    let sample_view = match pane.drawn {
        Some((drawn_for, bounds)) if drawn_for == view => bounds,
        _ => view,
    };
    let (entries, sampled) = sync(pane, state, sample_view);
    let mut plot = Plot::new("plot")
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        // Our own cross, not egui_plot's hover crosshair lines.
        .show_x(false)
        .show_y(false)
        .show_grid(session_view.grid)
        .legend(Legend::default());
    if session_view.lock_aspect {
        plot = plot.data_aspect(1.0);
    }
    // The cross's colour, read before the closure borrows `ui` mutably.
    let cross = ui.visuals().weak_text_color();
    // The active-pane border: in Plot mode the plot has the keys.
    let area = ui.max_rect();
    let border = egui::Stroke::new(2.0, ui.visuals().selection.bg_fill);
    let response = plot.show(ui, |plot_ui| {
        plot_ui.set_plot_bounds(PlotBounds::from_min_max(
            [view.x.0, view.y.0],
            [view.x.1, view.y.1],
        ));
        for (entry, curve) in entries.iter().zip(sampled) {
            add_curve(plot_ui, entry, curve, colour(entry.index));
        }
        // The cross: unnamed, so the legend lists the curves only.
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
    let bounds = View {
        x: (b.min()[0], b.max()[0]),
        y: (b.min()[1], b.max()[1]),
    };
    let record = (view, bounds);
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

/// Adds one curve's items to the plot, all under its one legend name and colour: a region's
/// [`RegionFill`] first — under its lines —, then a `Points` (dots, of radius [`DOT_RADIUS`])
/// per polyline of a dots curve — a point set or a discrete curve —, a `Line` per solid
/// polyline otherwise, and a dashed `Line` per strict boundary. The bounds are set from the
/// session's view every frame, so a fill never widens them; a curve with only fills or only
/// dashed boundaries still appears in the legend through its named items.
fn add_curve<'a>(
    plot_ui: &mut PlotUi<'a>,
    entry: &CompiledEntry,
    sampled: &'a SampledCurve,
    color: egui::Color32,
) {
    if !sampled.fills.is_empty() {
        plot_ui.add(RegionFill {
            base: PlotItemBase::new(entry.name.clone()),
            polygons: &sampled.fills,
            color,
        });
    }
    let dots = entry.curve.style() == CurveStyle::Dots;
    for polyline in &sampled.lines {
        if dots {
            plot_ui.points(
                Points::new(entry.name.clone(), PlotPoints::from(polyline.as_slice()))
                    .radius(DOT_RADIUS as f32)
                    .color(color),
            );
        } else {
            plot_ui.line(
                // `allow_band(false)`: a band shape would not be a `Shape::Path`, and the
                // adaptive sampler's refined points are closer than a pixel near a vertex.
                Line::new(entry.name.clone(), PlotPoints::from(polyline.as_slice()))
                    .allow_band(false)
                    .color(color),
            );
        }
    }
    for polyline in &sampled.dashed {
        plot_ui.line(
            Line::new(entry.name.clone(), PlotPoints::from(polyline.as_slice()))
                .color(color)
                .style(LineStyle::dashed_loose()),
        );
    }
}

/// A region's fill: the convex cells of one curve, painted as one mesh. Cells drawn as separate
/// polygons are each anti-aliased at their edges, which shows the sampling grid as seams.
struct RegionFill<'a> {
    /// The item's legend name and state.
    base: PlotItemBase,
    /// The convex cells, in data coordinates.
    polygons: &'a [Vec<PlotPoint>],
    /// The curve's colour, which the legend swatch shows; the fill is [`fill_colour`] of it.
    color: egui::Color32,
}

impl PlotItem for RegionFill<'_> {
    fn shapes(&self, _ui: &egui::Ui, transform: &PlotTransform, shapes: &mut Vec<egui::Shape>) {
        let mesh = region_mesh(
            self.polygons,
            |point| transform.position_from_point(&point),
            fill_colour(self.color),
        );
        shapes.push(egui::Shape::mesh(mesh));
    }

    fn initialize(&mut self, _x_range: std::ops::RangeInclusive<f64>) {}

    fn color(&self) -> egui::Color32 {
        self.color
    }

    fn geometry(&self) -> PlotGeometry<'_> {
        // A fill has nothing to hover.
        PlotGeometry::None
    }

    fn bounds(&self) -> PlotBounds {
        // The pane sets the bounds itself.
        PlotBounds::NOTHING
    }

    fn base(&self) -> &PlotItemBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut PlotItemBase {
        &mut self.base
    }
}

/// One mesh of the convex `polygons`, each a triangle fan in `color` at the screen positions
/// `to_screen` gives. A polygon of fewer than three points fills nothing.
fn region_mesh(
    polygons: &[Vec<PlotPoint>],
    to_screen: impl Fn(PlotPoint) -> egui::Pos2,
    color: egui::Color32,
) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    for polygon in polygons.iter().filter(|polygon| polygon.len() >= 3) {
        // The mesh indexes its vertices with `u32`; a pane has far fewer cells than that.
        let first = mesh.vertices.len() as u32;
        for &point in polygon {
            mesh.colored_vertex(to_screen(point), color);
        }
        for next in 1..polygon.len() as u32 - 1 {
            mesh.add_triangle(first, first + next, first + next + 1);
        }
    }
    mesh
}

/// The fill colour of a region's polygons: the curve's colour at [`FILL_OPACITY`] as an 8-bit
/// alpha — the SVG's `fill-opacity` and the PNG's fill alpha.
fn fill_colour(color: egui::Color32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (FILL_OPACITY * 255.0).round() as u8,
    )
}

/// The plot's mouse actions of this frame, each only while the pointer is over the plot: a drag
/// pans the view by the data delta — dragging right moves the view left — a wheel notch zooms at
/// the pointer's data position (one notch is one step, read from the raw `MouseWheel` events, not
/// egui's smoothed scroll delta), a click places the cross.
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
        // The wheel zooms at the hover position: `interact_pointer_pos` is only set while the
        // widget is clicked or dragged, never on a plain hover.
        if wheel != 0.0
            && let Some(point) = plot_response
                .hover_pos()
                .map(|pos| transform.value_from_position(pos))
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
        && let Some(point) = plot_response
            .interact_pointer_pos()
            .map(|pos| transform.value_from_position(pos))
    {
        actions.push(Action::PlotSetCross {
            x: point.x,
            y: point.y,
        });
    }
    actions
}

/// The rect's size in whole pixels.
fn pixel_size(rect: egui::Rect) -> (u32, u32) {
    (rect.width().round() as u32, rect.height().round() as u32)
}

/// Brings the pane's caches up to date for `view` and returns the compiled entries with their
/// sampled geometry. The compiled curves are rebuilt only when the session's curves or the angle
/// unit changed — compared in place, cloned only then — and the polylines only when the view or
/// the pane's pixel size changed, so a pan or zoom does not recompile.
fn sync<'a>(
    pane: &'a mut PlotPane,
    state: &AppState,
    view: View,
) -> (&'a [CompiledEntry], &'a [SampledCurve]) {
    sync_compiled(pane, state);
    let size = state.plot.pane;
    if !matches!(&pane.sampled, Some(cache) if cache.view == view && cache.pane == size)
        && let Some(compiled) = &pane.compiled
    {
        let (cache, count) = resample(&compiled.entries, view, size);
        pane.samples += count;
        pane.sampled = Some(cache);
    }
    let entries = match &pane.compiled {
        Some(cache) => cache.entries.as_slice(),
        None => &[],
    };
    let sampled = match &pane.sampled {
        Some(cache) => cache.curves.as_slice(),
        None => &[],
    };
    (entries, sampled)
}

/// Brings the pane's compiled cache up to date for the session's current curves and angle unit:
/// the curves are recompiled only when they or the angle unit changed — compared in place,
/// cloned only then — and the sampled polylines are dropped with them, so a pan or zoom keeps
/// the compiled curves.
fn sync_compiled(pane: &mut PlotPane, state: &AppState) {
    let angle = plot_angle(state.session.settings().angle_unit);
    let curves = state.session.curves();
    if !matches!(&pane.compiled, Some(cache) if cache.curves.as_slice() == curves && cache.angle == angle)
    {
        pane.compiled = Some(compile_all(&state.session, curves, angle));
        pane.sampled = None;
    }
}

/// The session's stored view as acas-plot's [`View`] (not the aspect-widened one egui_plot
/// draws).
fn stored_view(state: &AppState) -> View {
    let view = state.session.plot_view();
    View {
        x: view.x,
        y: view.y,
    }
}

/// The colour of the curve at session position `i`: the plot crate's palette, indexed by
/// session position, so the window agrees with the SVG export and MCP pictures.
fn colour(i: usize) -> egui::Color32 {
    let [r, g, b] = acas_plot::PALETTE[i % acas_plot::PALETTE.len()];
    egui::Color32::from_rgb(r, g, b)
}

/// The plot as an SVG document: the session's curves —
/// from the pane's compiled cache, brought up to date first — each sampled at the picture's size
/// over the session's stored view (not the aspect-widened one the pane draws), fills and dashed
/// boundaries included, then drawn by [`acas_plot::svg::render`] with the palette colour of the
/// curve's session position and its legend name per curve and the view's grid flag. The
/// picture's size is the pane's pixel size while it is shown, else [`FALLBACK_SIZE`].
pub(crate) fn svg_of(state: &AppState, pane: &mut PlotPane) -> String {
    let size = pane.frame().map(pixel_size).unwrap_or(FALLBACK_SIZE);
    sync_compiled(pane, state);
    let view = stored_view(state);
    let entries = match &pane.compiled {
        Some(cache) => cache.entries.as_slice(),
        None => &[],
    };
    let curves = entries
        .iter()
        .map(|entry| {
            let colour = colour(entry.index);
            SvgCurve {
                polylines: entry.curve.sample(entry.range, &view, size),
                rgb: [colour.r(), colour.g(), colour.b()],
                label: entry.name.clone(),
                dots: entry.curve.style() == CurveStyle::Dots,
                fills: entry.curve.fill(&view, size),
                dashed: entry.curve.dashed(&view, size),
            }
        })
        .collect::<Vec<_>>();
    acas_plot::svg::render(&curves, &view, size, state.session.plot_view().grid)
}

/// Compiles the session's `curves` in `angle` (see [`compile_session_curve`]) into a cache keyed
/// by them. A curve that fails to classify or compile is skipped silently.
fn compile_all(session: &Session, curves: &[Curve], angle: Angle) -> CompiledCache {
    let entries = curves
        .iter()
        .enumerate()
        .filter_map(|(index, curve)| {
            Some(CompiledEntry {
                index,
                curve: compile_session_curve(curve, angle).ok()?,
                range: param_range(curve.range.as_ref(), angle),
                name: legend_name(session, curve),
            })
        })
        .collect();
    CompiledCache {
        curves: curves.to_vec(),
        angle,
        entries,
    }
}

/// Samples the compiled `entries` across `view` for a pane of `size` pixels: their solid
/// polylines, fill polygons and dashed boundaries as plot points, in order, and how many curves
/// were sampled.
fn resample(entries: &[CompiledEntry], view: View, size: (u32, u32)) -> (SampleCache, u64) {
    let mut samples = 0;
    let curves = entries
        .iter()
        .map(|entry| {
            samples += 1;
            SampledCurve {
                lines: plot_points(entry.curve.sample(entry.range, &view, size)),
                fills: plot_points(entry.curve.fill(&view, size)),
                dashed: plot_points(entry.curve.dashed(&view, size)),
            }
        })
        .collect();
    (
        SampleCache {
            view,
            pane: size,
            curves,
        },
        samples,
    )
}

/// The sampled polylines as plot points.
fn plot_points(polylines: Vec<Polyline>) -> Polylines {
    polylines
        .into_iter()
        .map(|polyline| {
            polyline
                .into_iter()
                .map(PlotPoint::from)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The curve's legend name: `#n: <canonical text>` with `n` the source entry's position, or just
/// the canonical text when the curve came from no entry, then each [`Curve::domain`] relation's
/// canonical text, comma-separated — `#11: x^3, x < 0`.
fn legend_name(session: &Session, curve: &Curve) -> String {
    let text = print_canonical(&curve.expr);
    let name = match session.curve_position(curve) {
        Some(n) => format!("#{n}: {text}"),
        None => text,
    };
    with_domain(name, &curve.domain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use acas_expr::parser::{ParseContext, parse};
    use acas_plot::classify;

    fn curve(text: &str) -> Curve {
        Curve {
            expr: parse(text, &ParseContext::default()).expect("parses"),
            source: None,
            range: None,
            discrete: None,
            domain: Vec::new(),
        }
    }

    #[test]
    fn the_legend_names_the_domain_of_a_curve() {
        let mut cut = curve("x^3");
        assert_eq!(legend_name(&Session::new(), &cut), "x^3");
        cut.domain = vec![curve("x > 0").expr, curve("x <= 3").expr];
        assert_eq!(legend_name(&Session::new(), &cut), "x^3, x > 0, x <= 3");
    }

    #[test]
    fn a_curve_keeps_its_session_colour_when_an_earlier_one_fails_to_compile() {
        let curves = [curve("x /= 1"), curve("x^2"), curve("x+1")];
        assert!(
            classify(&curves[0].expr).is_err(),
            "an inequality does not plot"
        );
        let cache = compile_all(&Session::new(), &curves, Angle::Radian);
        let indices: Vec<usize> = cache.entries.iter().map(|e| e.index).collect();
        assert_eq!(
            indices,
            [1, 2],
            "the session positions of the compiled curves"
        );
        let [r, g, b] = acas_plot::PALETTE[1];
        assert_eq!(
            colour(cache.entries[0].index),
            egui::Color32::from_rgb(r, g, b)
        );
    }

    #[test]
    fn a_region_is_one_mesh_of_its_cells() {
        // Two adjacent cells and a degenerate polygon that fills nothing.
        let cells = vec![
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0]],
            vec![[3.0, 0.0], [4.0, 0.0]],
        ];
        let color = fill_colour(colour(0));
        let cells = plot_points(cells);
        let mesh = region_mesh(&cells, |p| egui::pos2(p.x as f32, p.y as f32), color);
        assert_eq!(mesh.vertices.len(), 8);
        assert_eq!(mesh.indices, [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        assert!(mesh.vertices.iter().all(|v| v.color == color));
        assert_eq!(mesh.vertices[5].pos, egui::pos2(2.0, 0.0));
    }
}
