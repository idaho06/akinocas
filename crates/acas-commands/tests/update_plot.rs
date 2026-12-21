//! The plot commands: `P` adds the highlighted entry or the selection to the plot as written,
//! with definitions expanded; the pane opens Beside; Plot mode; `Esc`; the pane's place; Clear
//! plot.

use acas_commands::{Action, AppState, CommandId, Effect, MessageKind, Mode, Registry, update};
use acas_engine::{EngineOp, EngineOutput};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Path};
use acas_session::{AngleUnit, PanePlace, Provenance};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// A state with `texts` authored as entries #1, #2, …, the last one highlighted. Each text is
/// parsed in the session's context, so earlier definitions are known.
fn with_entries(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr =
            parse(text, &state.session.parse_context()).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

/// Runs `id`, which must have no effects.
fn quiet(state: &mut AppState, id: &str) {
    let effects = run(state, id);
    assert!(effects.is_empty(), "{id}: {effects:?}");
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn curve_exprs(state: &AppState) -> Vec<Expr> {
    state
        .session
        .curves()
        .iter()
        .map(|c| c.expr.clone())
        .collect()
}

#[track_caller]
fn assert_error(state: &AppState, text: &str) {
    assert_eq!(status(state), text);
    assert!(
        state
            .message
            .as_ref()
            .is_some_and(|m| m.kind == MessageKind::Error)
    );
}

/// `P` on what cannot be plotted as written, the engine answering with the expression
/// unchanged.
fn plot_unsimplified(state: &mut AppState) {
    let effects = run(state, "plot.add");
    let [Effect::RunEngine(job, request)] = effects.as_slice() else {
        panic!("expected one engine job: {effects:?}");
    };
    let EngineOp::Simplify { expr, .. } = &request.op else {
        panic!("{:?}", request.op);
    };
    let reply = Ok(EngineOutput {
        results: vec![expr.clone()],
        note: None,
        warning: None,
    });
    update(state, &Registry::builtin(), Action::EngineDone(*job, reply));
}

// ---------------------------------------------------------------- plot.add

#[test]
fn p_plots_the_highlighted_entry_opens_the_pane_and_enters_plot_mode() {
    let mut state = with_entries(&["x^2"]);
    let id = state.highlight.expect("highlighted");
    assert_eq!(state.session.pane(), PanePlace::Hidden);
    quiet(&mut state, "plot.add");
    assert_eq!(curve_exprs(&state), [typed("x^2")]);
    let curve = &state.session.curves()[0];
    assert_eq!(curve.source, Some(id));
    assert_eq!(curve.range, None);
    // The first P opens the pane Beside.
    assert_eq!(state.session.pane(), PanePlace::Beside);
    assert_eq!(state.mode, Mode::Plot);
    assert_eq!(state.message, None);
}

#[test]
fn p_keeps_the_pane_where_it_is() {
    let mut state = with_entries(&["x^2"]);
    state.session.set_pane(PanePlace::Under);
    quiet(&mut state, "plot.add");
    assert_eq!(state.session.pane(), PanePlace::Under);
}

#[test]
fn p_plots_the_selected_part() {
    let mut state = with_entries(&["x^2 + sin(x)"]);
    quiet(&mut state, "select.start");
    state.selection = Some(Path(vec![1]));
    quiet(&mut state, "plot.add");
    assert_eq!(curve_exprs(&state), [typed("sin(x)")]);
    assert_eq!(state.mode, Mode::Plot);
    assert_eq!(state.selection, None);
}

#[test]
fn p_plots_as_written_with_definitions_expanded() {
    // No engine, no simplification; definitions expanded in the tree.
    let mut state = with_entries(&["f(x) := x^2", "a := 3", "f(x) + a*x"]);
    quiet(&mut state, "plot.add");
    assert_eq!(curve_exprs(&state), [typed("x^2 + 3*x")]);
}

#[test]
fn the_curve_is_a_copy_of_the_expression_when_plotted() {
    // A later definition change leaves the curve as it was.
    let mut state = with_entries(&["a := 3", "a*x"]);
    quiet(&mut state, "plot.add");
    state
        .session
        .append(typed("a := 5"), None, Provenance::Authored);
    assert_eq!(curve_exprs(&state), [typed("3*x")]);
}

#[test]
fn a_parametric_curve_gets_minus_pi_to_pi_by_default() {
    // The default range for a 2-vector: P opens the range form, and Enter takes −π..π.
    let mut state = with_entries(&["[cos(t), sin(t)]"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "form.submit");
    let curve = &state.session.curves()[0];
    assert_eq!(curve.range, Some((typed("-pi"), typed("pi"))));
}

#[test]
fn p_works_in_plot_mode_and_does_not_add_a_copy() {
    // In the plot window: P plots the highlighted algebra entry. The same entry again makes
    // no copy.
    let mut state = with_entries(&["x^2", "sin(x)"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.add");
    assert_eq!(curve_exprs(&state), [typed("sin(x)")]);
    assert_eq!(state.mode, Mode::Plot);
}

#[test]
fn what_cannot_be_plotted_is_refused_with_the_reason() {
    for (text, message) in [
        ("erf(x)", "Plot: cannot plot erf"),
        ("a^2 + b", "Plot: cannot plot a surface"),
        ("x < 1", "Plot: cannot plot an inequality"),
        ("[x, y]", "Plot: cannot plot a vector"),
        ("diff(x^2, x)", "Plot: cannot plot diff"),
    ] {
        let mut state = with_entries(&[text]);
        plot_unsimplified(&mut state);
        assert_error(&state, message);
        assert!(state.session.curves().is_empty(), "{text}");
        assert_eq!(state.session.pane(), PanePlace::Hidden, "{text}");
        assert_eq!(state.mode, Mode::Home, "{text}");
    }
}

#[test]
fn a_piecewise_is_added_as_one_curve() {
    let mut state = with_entries(&["piecewise(x^2, x < 0, x + 1)"]);
    quiet(&mut state, "plot.add");
    assert_eq!(curve_exprs(&state), [typed("piecewise(x^2, x < 0, x + 1)")]);
    assert_eq!(state.mode, Mode::Plot);
}

#[test]
fn a_piecewise_with_a_defined_parameter_plots_and_with_a_free_one_is_refused() {
    let mut state = with_entries(&[
        "m := 4",
        "piecewise(m, r = 1, (r - r^(m + 1))/(1 - r), r /= 1)",
    ]);
    quiet(&mut state, "plot.add");
    assert_eq!(state.session.curves().len(), 1);
    let mut state = with_entries(&["piecewise(m, r = 1, 0)"]);
    quiet(&mut state, "plot.add");
    assert_error(&state, "Plot: cannot plot a surface");
}

#[test]
fn a_recursive_definition_is_refused() {
    let mut state = with_entries(&["f(x) := f(x) + 1", "f(x)"]);
    quiet(&mut state, "plot.add");
    assert!(status(&state).starts_with("Plot: "), "{}", status(&state));
    assert!(state.session.curves().is_empty());
}

#[test]
fn a_comment_cannot_be_plotted() {
    let mut state = AppState::new();
    let id = state.session.append_comment("a note".into());
    state.highlight = Some(id);
    quiet(&mut state, "plot.add");
    assert!(state.session.curves().is_empty());
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn degrees_do_not_stop_a_plot() {
    let mut state = with_entries(&["sin(x)"]);
    let mut settings = state.session.settings().clone();
    settings.angle_unit = AngleUnit::Degree;
    state.session.set_settings(settings);
    quiet(&mut state, "plot.add");
    assert_eq!(curve_exprs(&state), [typed("sin(x)")]);
}

#[test]
fn plotting_is_undoable() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "edit.undo");
    assert!(state.session.curves().is_empty());
    assert_eq!(state.session.entries().len(), 1);
}

// ---------------------------------------------------------------- Plot mode and the pane

#[test]
fn esc_in_plot_mode_goes_home_and_keeps_the_pane() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.exit");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.session.pane(), PanePlace::Beside);
    assert_eq!(state.session.curves().len(), 1);
}

#[test]
fn view_plot_pane_toggles_hidden_and_back_to_beside_by_default() {
    // F6 / View ▸ Show/hide plot pane is a pure toggle, not a cycle.
    let mut state = AppState::new();
    quiet(&mut state, "view.plot_pane");
    assert_eq!(state.session.pane(), PanePlace::Beside);
    quiet(&mut state, "view.plot_pane");
    assert_eq!(state.session.pane(), PanePlace::Hidden);
    quiet(&mut state, "view.plot_pane");
    assert_eq!(state.session.pane(), PanePlace::Beside);
}

#[test]
fn view_plot_pane_reopens_the_pane_where_it_was_last_visible() {
    let mut state = AppState::new();
    quiet(&mut state, "view.plot_pane_location"); // Hidden -> Beside
    quiet(&mut state, "view.plot_pane_location"); // Beside -> Under
    assert_eq!(state.session.pane(), PanePlace::Under);
    quiet(&mut state, "view.plot_pane"); // hide
    assert_eq!(state.session.pane(), PanePlace::Hidden);
    quiet(&mut state, "view.plot_pane"); // show again, at Under
    assert_eq!(state.session.pane(), PanePlace::Under);
}

#[test]
fn the_location_command_switches_beside_under_and_never_hides() {
    // View ▸ Plot pane location only moves a shown pane.
    let mut state = AppState::new();
    use PanePlace::{Beside, Under};
    quiet(&mut state, "view.plot_pane_location");
    assert_eq!(state.session.pane(), Beside, "from Hidden it shows Beside");
    quiet(&mut state, "view.plot_pane_location");
    assert_eq!(state.session.pane(), Under);
    quiet(&mut state, "view.plot_pane_location");
    assert_eq!(state.session.pane(), Beside);
    quiet(&mut state, "view.plot_pane_location");
    assert_eq!(state.session.pane(), Under);
}

#[test]
fn hiding_the_pane_leaves_plot_mode() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "plot.add");
    assert_eq!(state.mode, Mode::Plot);
    quiet(&mut state, "view.plot_pane");
    assert_eq!(state.session.pane(), PanePlace::Hidden);
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn showing_the_pane_from_home_stays_in_home() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "view.plot_pane");
    assert_eq!(state.session.pane(), PanePlace::Beside);
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn p_opens_the_pane_at_its_last_visible_place() {
    let mut state = with_entries(&["x^2"]);
    quiet(&mut state, "view.plot_pane"); // Beside
    quiet(&mut state, "view.plot_pane_location"); // Under
    quiet(&mut state, "view.plot_pane"); // Hidden, last visible Under
    quiet(&mut state, "plot.add");
    assert_eq!(state.session.pane(), PanePlace::Under);
    assert_eq!(state.mode, Mode::Plot);
}

#[test]
fn clear_plot_removes_every_curve_undoably() {
    let mut state = with_entries(&["x^2", "sin(x)"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "nav.prev");
    quiet(&mut state, "plot.add");
    assert_eq!(state.session.curves().len(), 2);
    quiet(&mut state, "plot.clear");
    assert!(state.session.curves().is_empty());
    assert_eq!(state.session.pane(), PanePlace::Beside);
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "edit.undo");
    assert_eq!(state.session.curves().len(), 2);
}

#[test]
fn the_plot_commands_work_while_a_job_runs() {
    // Plotting needs no engine, so it is not refused while busy.
    let mut state = with_entries(&["x^2"]);
    let effects = run(&mut state, "algebra.simplify");
    assert!(effects.is_empty());
    let effects = run(&mut state, "form.submit");
    assert!(matches!(effects.as_slice(), [Effect::RunEngine(..)]));
    assert!(state.busy());
    quiet(&mut state, "plot.add");
    assert_eq!(state.session.curves().len(), 1);
}

#[test]
fn p_on_an_expression_already_plotted_makes_it_current_instead_of_adding_it() {
    // Pressing P again on an already plotted entry makes it current: no copy, so no new colour
    // and no legend merge.
    let mut state = with_entries(&["x^2", "sin(x)"]);
    quiet(&mut state, "plot.add");
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "nav.prev");
    quiet(&mut state, "plot.add");
    assert_eq!(state.plot.current, 1);
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "nav.next");
    quiet(&mut state, "plot.add");
    assert_eq!(curve_exprs(&state), [typed("sin(x)"), typed("x^2")]);
    assert_eq!(state.plot.current, 0);
    assert_eq!(state.mode, Mode::Plot);
    // No undo step for a curve that was not added.
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "edit.undo");
    assert_eq!(curve_exprs(&state), [typed("sin(x)")]);
}
