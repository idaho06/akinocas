//! Forms for App commands: Plot options (`O`) and the parameter range of a parametric curve
//! (min and max prompted, −π..π). These forms have no expression field.

use std::f64::consts::PI;

use acas_commands::{
    Action, AppState, ArgKind, CommandId, Effect, FieldKind, FormState, Mode, Registry, update,
};
use acas_engine::{EngineOp, EngineOutput};
use acas_expr::Expr;
use acas_expr::parser::{ParseContext, parse};
use acas_session::{PlotView, Provenance};

fn registry() -> Registry {
    Registry::builtin()
}

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn with_entries(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let id = state
            .session
            .append(typed(text), Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

/// A session whose one highlighted entry is the list of `items`, built here because the parser
/// does not read a bracket list that mixes lists and expressions.
fn with_list(items: &[&str]) -> AppState {
    let mut state = AppState::new();
    let list = acas_expr::build::vector(items.iter().map(|text| typed(text)).collect());
    let id = state
        .session
        .append(list, Some("a list".to_string()), Provenance::Authored);
    state.highlight = Some(id);
    state
}

fn quiet(state: &mut AppState, id: &str) {
    let effects = update(state, &registry(), Action::Run(CommandId::new(id)));
    assert!(effects.is_empty(), "{id}: {effects:?}");
}

fn edit(state: &mut AppState, field: usize, text: &str) {
    let effects = update(state, &registry(), Action::FormEdit(field, text.into()));
    assert!(effects.is_empty());
}

fn form(state: &AppState) -> &FormState {
    state.form.as_ref().expect("a form is open")
}

fn names(state: &AppState) -> Vec<&str> {
    form(state).fields.iter().map(|f| f.name.as_str()).collect()
}

fn labels(state: &AppState) -> Vec<&str> {
    form(state)
        .fields
        .iter()
        .map(|f| f.label.as_str())
        .collect()
}

fn texts(state: &AppState) -> Vec<&str> {
    form(state).fields.iter().map(|f| f.text.as_str()).collect()
}

#[track_caller]
fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-12, "{actual} ≠ {expected}");
}

// ---------------------------------------------------------------- the registry

#[test]
fn plot_options_is_available_on_o_in_plot_mode_and_in_the_menu() {
    let reg = registry();
    let spec = reg.get("plot.options").expect("plot.options");
    assert!(spec.available);
    assert_eq!(spec.default_keys, ["O"]);
    assert_eq!(spec.modes, [Mode::Home, Mode::Select, Mode::Plot]);
    assert!(spec.menu.is_some());
}

// ---------------------------------------------------------------- Plot options

#[test]
fn o_opens_the_options_form_with_the_view_and_no_expression_field() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.options");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        names(&state),
        ["xmin", "xmax", "ymin", "ymax", "lock", "grid"]
    );
    assert_eq!(
        labels(&state),
        ["x min", "x max", "y min", "y max", "Aspect lock", "Grid"]
    );
    assert_eq!(texts(&state), ["-5", "5", "-5", "5", "Yes", "Yes"]);
    assert!(
        form(&state)
            .fields
            .iter()
            .all(|f| f.kind != FieldKind::Target)
    );
    assert!(matches!(
        form(&state).fields[4].kind,
        FieldKind::Arg(ArgKind::Choice { .. })
    ));
    assert_eq!(form(&state).focus, 0);
}

#[test]
fn the_form_shows_the_current_view() {
    let mut state = with_entries(&["x^2"]);
    state.session.set_plot_view(PlotView {
        x: (-1.5, 2.0),
        y: (0.0, 10.0),
        lock_aspect: true,
        grid: false,
    });
    quiet(&mut state, "plot.options");
    assert_eq!(texts(&state), ["-1.5", "2", "0", "10", "Yes", "No"]);
}

#[test]
fn enter_sets_the_view_from_the_fields_and_goes_back() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.options");
    edit(&mut state, 0, "-pi");
    edit(&mut state, 1, "2*pi");
    edit(&mut state, 3, "1/2");
    edit(&mut state, 4, "y");
    edit(&mut state, 5, "n");
    quiet(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Plot);
    assert!(state.form.is_none());
    let v = *state.session.plot_view();
    assert_near(v.x.0, -PI);
    assert_near(v.x.1, 2.0 * PI);
    assert_eq!(v.y, (-5.0, 0.5));
    assert!(v.lock_aspect);
    assert!(!v.grid);
}

#[test]
fn options_from_the_menu_go_back_home() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.options");
    quiet(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(*state.session.plot_view(), PlotView::default());
}

#[test]
fn the_options_are_not_an_undo_step() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.options");
    edit(&mut state, 5, "n");
    let could_undo = state.session.can_undo();
    quiet(&mut state, "form.submit");
    assert!(!state.session.plot_view().grid);
    assert_eq!(state.session.can_undo(), could_undo);
    // The next undo takes back the entry's append, and the grid stays off.
    quiet(&mut state, "edit.undo");
    assert!(state.session.entries().is_empty());
    assert!(!state.session.plot_view().grid);
}

#[test]
fn esc_leaves_the_view_as_it_was() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.options");
    edit(&mut state, 0, "-1");
    quiet(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Plot);
    assert_eq!(*state.session.plot_view(), PlotView::default());
}

#[test]
fn a_bad_bound_keeps_the_form_open_with_the_error_on_it() {
    for (field, text) in [(0, "2+"), (1, "a"), (2, "sqrt(-1)"), (3, "1/0")] {
        let mut state = with_entries(&["x^2"]);
        quiet(&mut state, "plot.options");
        edit(&mut state, field, text);
        quiet(&mut state, "form.submit");
        assert_eq!(state.mode, Mode::Form, "{text}");
        assert!(form(&state).fields[field].error.is_some(), "{text}");
        assert_eq!(*state.session.plot_view(), PlotView::default(), "{text}");
    }
}

#[test]
fn a_minimum_not_below_its_maximum_is_refused_on_the_maximum() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.options");
    edit(&mut state, 2, "3");
    edit(&mut state, 3, "3");
    quiet(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        form(&state).fields[3].error.as_deref(),
        Some("must be more than y min")
    );
    assert_eq!(form(&state).fields[2].error, None);
}

// ---------------------------------------------------------------- a parametric curve's range

#[test]
fn p_on_a_two_vector_asks_for_the_parameter_s_range() {
    let mut state = with_entries(&["[cos(t), sin(t)]"]);
    quiet(&mut state, "plot.add");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(names(&state), ["min", "max", "points"]);
    assert_eq!(labels(&state), ["t min", "t max", "points"]);
    assert_eq!(texts(&state), ["-pi", "pi", ""]);
    assert!(state.session.curves().is_empty());
}

#[test]
fn enter_plots_it_on_the_range_as_typed() {
    let mut state = with_entries(&["[cos(t), sin(t)]"]);
    quiet(&mut state, "plot.add");
    edit(&mut state, 0, "0");
    quiet(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Plot);
    let curve = &state.session.curves()[0];
    assert_eq!(curve.expr, typed("[cos(t), sin(t)]"));
    assert_eq!(curve.range, Some((typed("0"), typed("pi"))));
    assert_eq!(curve.discrete, None, "an empty points field is continuous");
    assert_eq!(curve.source, state.highlight);
}

#[test]
fn the_same_parametric_curve_on_the_same_range_is_not_added_twice() {
    // `P` again with the same range makes the curve current instead of adding a copy, as for
    // the other kinds.
    let mut state = with_entries(&["[cos(t), sin(t)]"]);
    for _ in 0..2 {
        quiet(&mut state, "plot.add");
        quiet(&mut state, "form.submit");
        quiet(&mut state, "plot.exit");
    }
    assert_eq!(state.session.curves().len(), 1);
    // Another range is another curve.
    quiet(&mut state, "plot.add");
    edit(&mut state, 0, "0");
    quiet(&mut state, "form.submit");
    assert_eq!(state.session.curves().len(), 2);
    assert_eq!(state.plot.current, 1);
}

#[test]
fn esc_plots_nothing() {
    let mut state = with_entries(&["[cos(t), sin(t)]"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Home);
    assert!(state.session.curves().is_empty());
}

#[test]
fn a_bad_range_keeps_the_form_open() {
    let mut state = with_entries(&["[cos(t), sin(t)]"]);
    quiet(&mut state, "plot.add");
    edit(&mut state, 0, "pi");
    edit(&mut state, 1, "0");
    quiet(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        form(&state).fields[1].error.as_deref(),
        Some("must be more than t min")
    );
    edit(&mut state, 1, "u");
    quiet(&mut state, "form.submit");
    assert!(form(&state).fields[1].error.is_some());
    assert!(state.session.curves().is_empty());
}

#[test]
fn other_curves_need_no_form() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.add");
    assert_eq!(state.mode, Mode::Plot);
    assert!(state.form.is_none());
}

#[test]
fn a_range_too_narrow_to_draw_is_refused_on_the_maximum() {
    // [1e16, 1e16 + 2] is below float spacing, so the ticks and the cross could not move in it.
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.options");
    edit(&mut state, 0, "1e16");
    edit(&mut state, 1, "1e16 + 2");
    quiet(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        form(&state).fields[1].error.as_deref(),
        Some("the range is too narrow")
    );
    assert_eq!(*state.session.plot_view(), PlotView::default());
}

// ---------------------------------------------------------------- Discrete mode

fn submit_range(state: &mut AppState, min: &str, max: &str, points: &str) {
    edit(state, 0, min);
    edit(state, 1, max);
    edit(state, 2, points);
    quiet(state, "form.submit");
}

#[test]
fn a_point_count_makes_the_curve_discrete() {
    let mut state = with_entries(&["[cos(x deg), sin(x deg)]"]);
    quiet(&mut state, "plot.add");
    submit_range(&mut state, "0", "360", "13");
    assert_eq!(state.mode, Mode::Plot);
    let curve = &state.session.curves()[0];
    assert_eq!(curve.range, Some((typed("0"), typed("360"))));
    assert_eq!(curve.discrete, Some(13));
}

#[test]
fn the_same_curve_discrete_and_continuous_are_two_curves() {
    let mut state = with_entries(&["[cos(t), sin(t)]"]);
    for points in ["", "13", "13"] {
        quiet(&mut state, "plot.add");
        edit(&mut state, 2, points);
        quiet(&mut state, "form.submit");
        quiet(&mut state, "plot.exit");
    }
    assert_eq!(state.session.curves().len(), 2);
}

#[test]
fn a_bad_point_count_is_refused_on_the_points_field() {
    for bad in ["1", "0", "10001", "2.5", "-3", "many"] {
        let mut state = with_entries(&["[cos(t), sin(t)]"]);
        quiet(&mut state, "plot.add");
        edit(&mut state, 2, bad);
        quiet(&mut state, "form.submit");
        assert_eq!(state.mode, Mode::Form, "{bad}");
        assert_eq!(
            form(&state).fields[2].error.as_deref(),
            Some("a whole number from 2 to 10000"),
            "{bad}"
        );
        assert!(state.session.curves().is_empty(), "{bad}");
    }
    for good in ["2", "10000"] {
        let mut state = with_entries(&["[cos(t), sin(t)]"]);
        quiet(&mut state, "plot.add");
        edit(&mut state, 2, good);
        quiet(&mut state, "form.submit");
        assert_eq!(state.mode, Mode::Plot, "{good}");
    }
}

// ---------------------------------------------------------------- points, lists and families

#[test]
fn p_on_points_adds_them_with_no_form() {
    for text in ["[2, 3]", "[[2, 3], [-1, 1]]"] {
        let mut state = with_entries(&[text]);
        quiet(&mut state, "plot.add");
        assert_eq!(state.mode, Mode::Plot, "{text}");
        assert!(state.form.is_none(), "{text}");
        assert_eq!(state.session.curves().len(), 1, "{text}");
        assert_eq!(state.session.curves()[0].expr, typed(text), "{text}");
    }
}

#[test]
fn p_on_a_family_adds_one_curve_per_element_as_one_undo_step() {
    let mut state = with_entries(&["vector(x^2 - b*x + 1, b, -3, 3, 0.5)"]);
    quiet(&mut state, "plot.add");
    assert_eq!(state.mode, Mode::Plot);
    assert_eq!(state.session.curves().len(), 13);
    assert!(
        state
            .session
            .curves()
            .iter()
            .all(|curve| curve.source == state.highlight && curve.range.is_none())
    );
    assert_eq!(state.plot.current, 0, "the first curve is current");
    assert!(state.session.undo());
    assert!(state.session.curves().is_empty());
}

#[test]
fn p_again_on_a_family_adds_nothing() {
    let mut state = with_entries(&["[x, x^2, x^3]"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "plot.add");
    assert_eq!(state.session.curves().len(), 3);
}

#[test]
fn a_list_with_a_parametric_element_asks_for_one_range_and_adds_everything_on_submit() {
    let mut state = with_list(&["x", "x^2", "[cos(t), sin(t)]"]);
    quiet(&mut state, "plot.add");
    assert_eq!(state.mode, Mode::Form);
    assert!(
        state.session.curves().is_empty(),
        "nothing is added before the submit"
    );
    assert_eq!(labels(&state), ["t min", "t max", "points"]);
    submit_range(&mut state, "0", "pi", "");
    assert_eq!(state.mode, Mode::Plot);
    let curves = state.session.curves();
    assert_eq!(curves.len(), 3);
    assert_eq!(curves[0].range, None);
    assert_eq!(curves[2].range, Some((typed("0"), typed("pi"))));
    assert!(state.session.undo());
    assert!(state.session.curves().is_empty(), "one undo step");
}

#[test]
fn several_parametric_elements_share_the_range_and_the_count() {
    let mut state = with_entries(&["[[cos(t), sin(t)], [2 cos(t), 2 sin(t)]]"]);
    quiet(&mut state, "plot.add");
    assert_eq!(state.mode, Mode::Form);
    submit_range(&mut state, "0", "2 pi", "9");
    let curves = state.session.curves();
    assert_eq!(curves.len(), 2);
    for curve in curves {
        assert_eq!(curve.range, Some((typed("0"), typed("2 pi"))));
        assert_eq!(curve.discrete, Some(9));
    }
}

#[test]
fn esc_on_the_range_form_of_a_list_plots_nothing() {
    let mut state = with_list(&["x", "[cos(t), sin(t)]", "x^3"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Home);
    assert!(state.session.curves().is_empty());
}

#[test]
fn a_list_with_an_element_that_cannot_be_plotted_adds_nothing() {
    for (text, message) in [
        (
            "vector(x^k, k, 1, n)",
            "Plot: cannot plot a vector with non-numeric bounds",
        ),
        ("[x, erf(x), x^3]", "Plot: cannot plot erf"),
    ] {
        let mut state = with_entries(&[text]);
        let effects = update(
            &mut state,
            &registry(),
            Action::Run(CommandId::new("plot.add")),
        );
        let [Effect::RunEngine(job, request)] = effects.as_slice() else {
            panic!("{text}: expected one engine job: {effects:?}");
        };
        let EngineOp::Simplify { expr, .. } = &request.op else {
            panic!("{text}: {:?}", request.op);
        };
        // The engine finds nothing to change.
        let reply = Ok(EngineOutput {
            results: vec![expr.clone()],
            note: None,
            warning: None,
        });
        update(&mut state, &registry(), Action::EngineDone(*job, reply));
        assert_eq!(state.mode, Mode::Home, "{text}");
        assert!(state.session.curves().is_empty(), "{text}");
        assert_eq!(
            state.message.as_ref().map(|m| m.text.as_str()),
            Some(message),
            "{text}"
        );
    }
}
