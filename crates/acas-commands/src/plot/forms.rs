//! The forms of the plot commands (implementation-plan P7.9 loop c; ADR 0028 §12): `plot.options`
//! (O) sets the view's bounds, the aspect lock and the grid, and a parametric `plot.add` (P) asks
//! for the parameter's range before the curve is added (derive-reference §8).

use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name};
use acas_plot::Angle;
use acas_session::{Curve, PlotView};

use crate::effect::Effect;
use crate::form::{self, FieldKind, FormField, FormState};
use crate::spec::{ArgKind, ChoiceOption, CommandId, CommandSpec};
use crate::state::AppState;

use super::{angle_of, finish_add};

/// `plot.options` (O; the Plot menu's Plot options…): opens the options form (ADR 0028 §12;
/// implementation-plan P7.9 loop c) — the view's four bounds as expression fields and the aspect
/// lock and the grid as No/Yes choice fields, pre-filled with the current view. The form has no
/// expression field (see [`form::open_fields`]).
pub(crate) fn options(state: &mut AppState) {
    let view = *state.session.plot_view();
    let bound = |name: &str, label: &str, value: f64| {
        field(
            name,
            label,
            FieldKind::Arg(ArgKind::Expr { default: None }),
            format!("{value}"),
        )
    };
    let choice = |name: &str, label: &str, on: bool| {
        let text = if on { "Yes" } else { "No" };
        field(
            name,
            label,
            FieldKind::Arg(ArgKind::Choice {
                options: yes_no_options(),
                default: text.to_string(),
            }),
            text.to_string(),
        )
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

/// A form field: `name`, `label`, `kind` and the initial `text`, with no error.
fn field(name: &str, label: &str, kind: FieldKind, text: String) -> FormField {
    FormField {
        name: name.to_string(),
        label: label.to_string(),
        kind,
        text,
        error: None,
    }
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
    let Some(bounds) = parse_bounds(state, &mut form, 4) else {
        return keep_open(state, spec, form);
    };
    let view = PlotView {
        x: (bounds[0].1, bounds[1].1),
        y: (bounds[2].1, bounds[3].1),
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
/// pending add in [`super::PlotState::pending`] is finished by the submit.
pub(crate) fn open_range_form(state: &mut AppState, param: &Name) {
    let bound = |name: &str, text: &str| {
        field(
            name,
            &format!("{} {name}", param.as_str()),
            FieldKind::Arg(ArgKind::Expr { default: None }),
            text.to_string(),
        )
    };
    form::open_fields(
        state,
        CommandId::new("plot.add"),
        vec![bound("min", "-pi"), bound("max", "pi")],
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
    let count = form.fields.len();
    let Some(bounds) = parse_bounds(state, &mut form, count) else {
        return keep_open(state, spec, form);
    };
    let curve = Curve {
        expr: pending.expr,
        source: pending.source,
        range: Some((bounds[0].0.clone(), bounds[1].0.clone())),
    };
    state.plot.pending = None;
    form::close(state);
    finish_add(state, curve);
    Vec::new()
}

/// Parses the first `count` of `form`'s fields as constant bounds (see [`parse_bound`]), setting
/// each failing field's error, and checks each pair of adjacent bounds (min, max): a min not
/// below its max sets the max field's error to `must be more than <the min field's label>`.
/// Returns the parsed `(expr, value)` bounds when every one of the `count` fields parsed and
/// every pair is ordered — `None` otherwise, and the caller keeps the form open.
fn parse_bounds(state: &AppState, form: &mut FormState, count: usize) -> Option<Vec<(Expr, f64)>> {
    let angle = angle_of(state);
    let ctx = state.session.parse_context();
    let mut bounds = Vec::with_capacity(count);
    for field in form.fields.iter_mut().take(count) {
        let text = field.text.clone();
        match parse_bound(&text, &ctx, angle) {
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
        if pair[0].1 >= pair[1].1 {
            let max = 2 * index + 1;
            form.fields[max].error =
                Some(format!("must be more than {}", form.fields[max - 1].label));
            valid = false;
        }
    }
    valid.then_some(bounds)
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
