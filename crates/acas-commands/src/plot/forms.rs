//! The forms of the plot commands: `plot.options` (O) sets the view's bounds, the
//! aspect lock and the grid, and a parametric `plot.add` (P) asks for the parameter's range
//! before the curve is added.

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name};
use acas_i18n::Lang;
use acas_plot::{Angle, CurveKind};
use acas_session::{MAX_DISCRETE, MIN_DISCRETE, PlotView};

use crate::effect::Effect;
use crate::form::{self, FieldKind, FormState};
use crate::localize;
use crate::spec::{ArgKind, CommandId, CommandSpec};
use crate::state::AppState;

use super::{angle, finish_add, store_view};

/// `plot.options` (O; the Plot menu's Plot options…): opens the options form —
/// the view's four bounds as expression fields and the aspect lock and the grid as No/Yes
/// choice fields, pre-filled with the current view. The form has no expression field (see
/// [`form::open_fields`]).
pub(crate) fn options(state: &mut AppState) {
    let view = *state.session.plot_view();
    let bound =
        |name: &str, label: &str, value: f64| form::expr_field(name, label, format!("{value}"));
    form::open_fields(
        state,
        CommandId::new("plot.options"),
        vec![
            bound("xmin", "x min", view.x.0),
            bound("xmax", "x max", view.x.1),
            bound("ymin", "y min", view.y.0),
            bound("ymax", "y max", view.y.1),
            form::yes_no_field("lock", "Aspect lock", view.lock_aspect),
            form::yes_no_field("grid", "Grid", view.grid),
        ],
    );
}

/// `form.submit` of the `plot.options` form: each of the four bounds is parsed and
/// evaluated as a constant — a parse error, a free variable or a non-finite value sets that
/// field's error — and a min not below its max sets the max field's error (`must be more than
/// x min`/`must be more than y min`), as does a range too narrow to draw (`the range is too
/// narrow`); the form stays open and the view is unchanged. On success the view is stored
/// through [`store_view`] — not undoable, and stored only when usable — and the form closes
/// back to the mode it was opened from (`return_mode`).
pub(crate) fn submit_options(
    state: &mut AppState,
    spec: &CommandSpec,
    mut form: FormState,
) -> Vec<Effect> {
    let Some(bounds) = parse_bounds(state, &mut form, 4) else {
        return form::refuse_submit(state, spec, form);
    };
    let view = PlotView {
        x: (bounds[0].1, bounds[1].1),
        y: (bounds[2].1, bounds[3].1),
        lock_aspect: form.fields[4].text == "Yes",
        grid: form.fields[5].text == "Yes",
    };
    // Through [`store_view`]: a view that cannot be drawn or moved is not stored, and the form
    // stays open.
    if !store_view(state, view) {
        return form::refuse_submit(state, spec, form);
    }
    form::close(state);
    Vec::new()
}

/// Opens `plot.add`'s parameter-range form for the parameter `param`: two expression fields
/// `min`/`max`, labelled after the parameter (`t min`, `t max`) and defaulting to −π..π, then a
/// plain `points` field, empty by default (empty = a continuous curve). Nothing is plotted yet —
/// the pending add in [`super::PlotState::pending`] is finished by the submit.
pub(crate) fn open_range_form(state: &mut AppState, param: &Name) {
    let bound = |name: &str, text: &str| {
        form::expr_field(name, &format!("{} {name}", param.as_str()), text)
    };
    form::open_fields(
        state,
        CommandId::new("plot.add"),
        vec![
            bound("min", "-pi"),
            bound("max", "pi"),
            // A plain text field: empty means a continuous curve, else a dot count.
            form::field(
                "points",
                "points",
                FieldKind::Arg(ArgKind::Int {
                    default: 0,
                    min: i64::from(MIN_DISCRETE),
                    max: i64::from(MAX_DISCRETE),
                }),
                "",
            ),
        ],
    );
}

/// `form.submit` of `plot.add`'s parameter-range form: each bound is parsed and
/// evaluated as a constant — a failure sets that field's error — and a min not below its max
/// sets the max field's error (`must be more than t min`), as does a range too narrow to draw;
/// the `points` field is empty for a continuous curve, else a whole number from 2 to 10000 — any
/// other text sets its error (`a whole number from 2 to 10000`). A refused field keeps the form
/// open and nothing is plotted. On success every pending curve that classifies as parametric
/// gets the range as typed, kept as the two parsed expressions, and the point count, and the
/// rest of `plot.add` follows ([`finish_add`]): the curves are added in one undo step, the first
/// of them becomes the current one, the pane opens Beside when it is Hidden, the selection is
/// cleared and the mode becomes Plot. Returns the effects of the mode change — a playing demo
/// stopped on the way into Plot mode.
pub(crate) fn submit_range(
    state: &mut AppState,
    spec: &CommandSpec,
    mut form: FormState,
) -> Vec<Effect> {
    // The pending add is only taken on success, so a refused submit can be tried again.
    if state.plot.pending.is_empty() {
        form::close(state);
        return Vec::new();
    }
    let Some(bounds) = parse_bounds(state, &mut form, 2) else {
        return form::refuse_submit(state, spec, form);
    };
    let Some(points) = parse_points(state.lang(), &mut form) else {
        return form::refuse_submit(state, spec, form);
    };
    let range = Some((bounds[0].0.clone(), bounds[1].0.clone()));
    let mut curves = std::mem::take(&mut state.plot.pending);
    for curve in &mut curves {
        if matches!(
            acas_plot::classify(&curve.expr),
            Ok(CurveKind::Parametric { .. })
        ) {
            curve.range = range.clone();
            curve.discrete = points;
        }
    }
    form::close(state);
    finish_add(state, curves)
}

/// The `points` field (the third one) of the range form: empty after trimming for a continuous
/// curve — `Some(None)` — else a whole number from [`MIN_DISCRETE`] to [`MAX_DISCRETE`] as
/// `Some(Some(count))`; any other text sets the field's error and gives `None`.
fn parse_points(lang: Lang, form: &mut FormState) -> Option<Option<u32>> {
    let field = form.fields.get_mut(2)?;
    let text = field.text.trim();
    if text.is_empty() {
        return Some(None);
    }
    match form::parse_int(lang, text, i64::from(MIN_DISCRETE), i64::from(MAX_DISCRETE)) {
        // The bounds keep the value inside a `u32`.
        Ok(value) => Some(Some(u32::try_from(value).ok()?)),
        Err(message) => {
            field.error = Some(message);
            None
        }
    }
}

/// Parses the first `count` of `form`'s fields as constant bounds (see [`parse_bound`]), setting
/// each failing field's error, and checks each pair of adjacent bounds (min, max): a min not
/// below its max sets the max field's error to `must be more than <the min field's label>`, and
/// an ordered pair whose range is too narrow to draw ([`drawable_range`]) sets it to `the range
/// is too narrow`. Returns the parsed `(expr, value)` bounds when every one of the
/// `count` fields parsed and every pair is ordered and drawable — `None` otherwise, and the
/// caller keeps the form open.
fn parse_bounds(state: &AppState, form: &mut FormState, count: usize) -> Option<Vec<(Expr, f64)>> {
    let angle = angle(state);
    let ctx = state.session.parse_context();
    let mut bounds = Vec::with_capacity(count);
    for field in form.fields.iter_mut().take(count) {
        match parse_bound(state.lang(), &field.text, &ctx, angle) {
            Ok(bound) => bounds.push(bound),
            Err(message) => field.error = Some(message),
        }
    }
    if bounds.len() != count {
        return None;
    }
    let mut valid = true;
    let (pairs, _) = bounds.as_chunks::<2>();
    for (index, pair) in pairs.iter().enumerate() {
        let max = 2 * index + 1;
        if pair[0].1 >= pair[1].1 {
            let label = form.fields[max - 1].label.clone();
            let shown = form::shown_label(state.lang(), &form.fields[max - 1]);
            form.fields[max].error = Some(state.trf(
                "msg-must-be-more",
                &[("label", &shown)],
                &format!("must be more than {label}"),
            ));
            valid = false;
        } else if !drawable_range((pair[0].1, pair[1].1)) {
            form.fields[max].error = Some(state.tr("msg-range-narrow", "the range is too narrow"));
            valid = false;
        }
    }
    valid.then_some(bounds)
}

/// Whether one axis's `(min, max)` range is drawable — [`PlotView::is_usable`] on a view whose
/// both axes are the range: both bounds and the span finite, `min < max`, and the
/// span at least `1e-12` times the larger bound's size, so a pixel step is still a change in
/// `f64`.
pub(crate) fn drawable_range(range: (f64, f64)) -> bool {
    PlotView {
        x: range,
        y: range,
        lock_aspect: false,
        grid: false,
    }
    .is_usable()
}

/// The form field text `text` parsed with `ctx` into the expression as typed and evaluated as a
/// constant in the angle unit `angle`: `Ok((expr, value))` when it parses, has no
/// free variable and evaluates to a finite number; `Err(message)` — the parse error's text or the
/// plot error's text (`cannot plot: a is not a plot variable`, `not a finite constant`, …) — for
/// the field's error.
pub(crate) fn parse_bound(
    lang: Lang,
    text: &str,
    ctx: &ParseContext,
    angle: Angle,
) -> Result<(Expr, f64), String> {
    let expr = parse(text.trim(), ctx).map_err(|error| localize::parse_error(lang, &error))?;
    let value =
        acas_plot::eval_const(&expr, angle).map_err(|error| localize::plot_error(lang, &error))?;
    Ok((expr, value))
}
