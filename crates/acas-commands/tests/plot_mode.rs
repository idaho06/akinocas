//! Plot mode: the cross, zoom, centre and reset, trace, the current curve, the mouse actions
//! and the status line.

use acas_commands::{Action, AppState, CommandId, Effect, MessageKind, Mode, Registry, update};
use acas_expr::parser::{ParseContext, parse};
use acas_session::{PlotView, Provenance};

fn registry() -> Registry {
    Registry::builtin()
}

/// A state with `texts` authored as entries #1, #2, …, each plotted in order (so the last one
/// is the current curve), in Plot mode, with a 500 × 400 px pane.
fn plotted(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{e:?}"));
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
        quiet(&mut state, "plot.add");
        // A 2-vector asks for its parameter range first; Enter takes −π..π.
        if state.mode == Mode::Form {
            quiet(&mut state, "form.submit");
        }
    }
    act(
        &mut state,
        Action::PlotResized {
            width: 500,
            height: 400,
        },
    );
    state
}

fn act(state: &mut AppState, action: Action) {
    let effects = update(state, &registry(), action);
    assert!(effects.is_empty(), "{effects:?}");
}

fn quiet(state: &mut AppState, id: &str) {
    act(state, Action::Run(CommandId::new(id)));
}

fn view(state: &AppState) -> ([f64; 2], [f64; 2]) {
    let v = state.session.plot_view();
    ([v.x.0, v.x.1], [v.y.0, v.y.1])
}

fn status(state: &AppState) -> String {
    state.status_text(&registry())
}

#[track_caller]
fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} ≠ {expected}");
}

#[track_caller]
fn assert_cross(state: &AppState, x: f64, y: f64) {
    assert_near(state.plot.cross[0], x);
    assert_near(state.plot.cross[1], y);
}

// ---------------------------------------------------------------- the key table

#[test]
fn the_plot_keys_have_our_aliases() {
    // F9 zooms in and F10 out.
    let reg = registry();
    for (id, keys) in [
        ("plot.cross_left", &["Left"][..]),
        ("plot.cross_right", &["Right"]),
        ("plot.cross_up", &["Up"]),
        ("plot.cross_down", &["Down"]),
        ("plot.cross_left_far", &["Shift+Left"]),
        ("plot.cross_right_far", &["Shift+Right"]),
        ("plot.cross_up_far", &["Shift+Up"]),
        ("plot.cross_down_far", &["Shift+Down"]),
        ("plot.zoom_in", &["F9", "+"]),
        ("plot.zoom_out", &["F10", "-"]),
        ("plot.zoom_in_y", &["F7"]),
        ("plot.zoom_out_y", &["F8"]),
        ("plot.zoom_in_x", &["Shift+F7"]),
        ("plot.zoom_out_x", &["Shift+F8"]),
        ("plot.center", &["C"]),
        ("plot.reset", &["R"]),
        ("plot.trace", &["F3", "T"]),
        ("plot.next_curve", &["Tab"]),
        ("plot.delete_curve", &["Delete"]),
    ] {
        let spec = reg.get(id).unwrap_or_else(|| panic!("no command {id}"));
        assert_eq!(spec.default_keys, keys, "{id}");
        assert_eq!(spec.modes, [Mode::Plot], "{id}");
        assert!(spec.available, "{id}");
    }
}

// ---------------------------------------------------------------- the cross

#[test]
fn the_cross_starts_at_one_one() {
    // The cross starts at (1, 1).
    let state = plotted(&["x^2"]);
    assert_cross(&state, 1.0, 1.0);
}

#[test]
fn an_arrow_moves_the_cross_one_pixel() {
    // The default view is 10 × 10 on a 500 × 400 pane: 0.02 across, 0.025 up.
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.cross_right");
    assert_cross(&state, 1.02, 1.0);
    quiet(&mut state, "plot.cross_up");
    assert_cross(&state, 1.02, 1.025);
    quiet(&mut state, "plot.cross_left");
    quiet(&mut state, "plot.cross_down");
    assert_cross(&state, 1.0, 1.0);
}

#[test]
fn shift_moves_it_ten_pixels() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.cross_right_far");
    quiet(&mut state, "plot.cross_down_far");
    assert_cross(&state, 1.2, 0.75);
    quiet(&mut state, "plot.cross_left_far");
    quiet(&mut state, "plot.cross_up_far");
    assert_cross(&state, 1.0, 1.0);
}

#[test]
fn the_pixel_follows_the_pane_s_size() {
    let mut state = plotted(&["x^2"]);
    act(
        &mut state,
        Action::PlotResized {
            width: 1000,
            height: 200,
        },
    );
    assert_eq!(state.plot.pane, (1000, 200));
    quiet(&mut state, "plot.cross_right");
    quiet(&mut state, "plot.cross_up");
    assert_cross(&state, 1.01, 1.05);
}

// ---------------------------------------------------------------- the view

#[test]
fn f9_zooms_in_and_f10_out_around_the_view_s_centre() {
    // F9 halves both ranges and F10 doubles them, keeping the centre.
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.zoom_in");
    assert_eq!(view(&state), ([-2.5, 2.5], [-2.5, 2.5]));
    quiet(&mut state, "plot.zoom_out");
    quiet(&mut state, "plot.zoom_out");
    assert_eq!(view(&state), ([-10.0, 10.0], [-10.0, 10.0]));
}

#[test]
fn zoom_can_take_one_axis() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.zoom_in_y");
    assert_eq!(view(&state), ([-5.0, 5.0], [-2.5, 2.5]));
    quiet(&mut state, "plot.zoom_out_x");
    assert_eq!(view(&state), ([-10.0, 10.0], [-2.5, 2.5]));
    quiet(&mut state, "plot.zoom_in_x");
    quiet(&mut state, "plot.zoom_out_y");
    assert_eq!(view(&state), ([-5.0, 5.0], [-5.0, 5.0]));
}

#[test]
fn the_view_does_not_go_into_the_undo_history() {
    // The view is not undoable: undo removes the curve, the view stays.
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.zoom_in");
    quiet(&mut state, "plot.exit");
    quiet(&mut state, "edit.undo");
    assert!(state.session.curves().is_empty(), "undo took the curve");
    assert_eq!(view(&state), ([-2.5, 2.5], [-2.5, 2.5]));
}

#[test]
fn c_centres_the_view_on_the_cross() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.center");
    assert_eq!(view(&state), ([-4.0, 6.0], [-4.0, 6.0]));
}

#[test]
fn r_resets_the_view_and_keeps_the_options() {
    let mut state = plotted(&["x^2"]);
    let mut options = *state.session.plot_view();
    options.grid = false;
    options.lock_aspect = true;
    state.session.set_plot_view(options);
    quiet(&mut state, "plot.zoom_in");
    quiet(&mut state, "plot.center");
    quiet(&mut state, "plot.reset");
    let v = *state.session.plot_view();
    let default = PlotView::default();
    assert_eq!((v.x, v.y), (default.x, default.y));
    assert!(!v.grid && v.lock_aspect);
}

// ---------------------------------------------------------------- the mouse

#[test]
fn a_drag_pans_the_view() {
    let mut state = plotted(&["x^2"]);
    act(&mut state, Action::PlotPan { dx: 1.5, dy: -2.0 });
    assert_eq!(view(&state), ([-3.5, 6.5], [-7.0, 3.0]));
}

#[test]
fn the_wheel_zooms_around_the_pointer() {
    let mut state = plotted(&["x^2"]);
    act(
        &mut state,
        Action::PlotZoomAt {
            x: 5.0,
            y: -5.0,
            factor: 0.5,
        },
    );
    assert_eq!(view(&state), ([0.0, 5.0], [-5.0, 0.0]));
}

#[test]
fn a_click_places_the_cross() {
    let mut state = plotted(&["x^2"]);
    act(&mut state, Action::PlotSetCross { x: -2.0, y: 3.5 });
    assert_cross(&state, -2.0, 3.5);
}

#[test]
fn a_click_on_the_pane_enters_plot_mode() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.exit");
    act(&mut state, Action::PlotSetCross { x: 0.0, y: 0.0 });
    assert_eq!(state.mode, Mode::Plot);
}

// ---------------------------------------------------------------- the status line

#[test]
fn the_status_line_shows_the_cross() {
    let mut state = plotted(&["x^2"]);
    assert_eq!(status(&state), "Cross x: 1 y: 1");
    act(
        &mut state,
        Action::PlotSetCross {
            x: -0.125,
            y: 1.0 / 3.0,
        },
    );
    assert_eq!(status(&state), "Cross x: -0.125 y: 0.3333");
    quiet(&mut state, "plot.exit");
    assert_eq!(status(&state), "typed");
}

// ---------------------------------------------------------------- trace

#[test]
fn trace_puts_the_cross_on_the_current_curve() {
    let mut state = plotted(&["x^2"]);
    act(&mut state, Action::PlotSetCross { x: 2.0, y: 0.0 });
    quiet(&mut state, "plot.trace");
    assert!(state.plot.trace);
    assert_cross(&state, 2.0, 4.0);
    assert_eq!(status(&state), "Tracing #1  Cross x: 2 y: 4");
}

#[test]
fn while_tracing_the_arrows_move_along_the_curve() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.trace");
    quiet(&mut state, "plot.cross_right");
    assert_cross(&state, 1.02, 1.0404);
    quiet(&mut state, "plot.cross_left_far");
    assert_cross(&state, 0.82, 0.82 * 0.82);
}

#[test]
fn up_and_down_change_the_traced_curve() {
    // Up and Down switch curve while tracing.
    let mut state = plotted(&["x^2", "x^3"]);
    quiet(&mut state, "plot.trace");
    assert_eq!(state.plot.current, 1);
    assert_cross(&state, 1.0, 1.0);
    act(&mut state, Action::PlotSetCross { x: 2.0, y: 0.0 });
    assert_cross(&state, 2.0, 8.0);
    quiet(&mut state, "plot.cross_up");
    assert_eq!(state.plot.current, 0);
    assert_cross(&state, 2.0, 4.0);
    quiet(&mut state, "plot.cross_down");
    assert_eq!(state.plot.current, 1);
    assert_cross(&state, 2.0, 8.0);
}

#[test]
fn tab_cycles_the_current_curve() {
    let mut state = plotted(&["x^2", "x^3", "x^4"]);
    assert_eq!(state.plot.current, 2);
    let mut seen = Vec::new();
    for _ in 0..3 {
        quiet(&mut state, "plot.next_curve");
        seen.push(state.plot.current);
    }
    assert_eq!(seen, [0, 1, 2]);
}

#[test]
fn trace_on_a_parametric_curve_steps_the_parameter() {
    // It starts at the middle of the range, t = 0, and one step is the range over the pane's
    // width.
    let mut state = plotted(&["[cos(t), sin(t)]"]);
    quiet(&mut state, "plot.trace");
    assert_cross(&state, 1.0, 0.0);
    assert_near(state.plot.trace_t, 0.0);
    quiet(&mut state, "plot.cross_right");
    let h = 2.0 * std::f64::consts::PI / 500.0;
    assert_near(state.plot.trace_t, h);
    assert_cross(&state, h.cos(), h.sin());
}

#[test]
fn trace_refuses_an_implicit_curve() {
    let mut state = plotted(&["x^2 + y^2 = 1"]);
    quiet(&mut state, "plot.trace");
    assert!(!state.plot.trace);
    assert_eq!(status(&state), "Trace: not for implicit curves");
    let error = state
        .message
        .as_ref()
        .is_some_and(|m| m.kind == MessageKind::Error);
    assert!(error);
}

/// A state with `[cos(t), sin(t)]` plotted as 12 discrete points, then the explicit curves
/// `texts`, in Plot mode.
fn plotted_after_dots(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    let dots = parse("[cos(t), sin(t)]", &ParseContext::default()).expect("parses");
    let id = state
        .session
        .append(dots, Some("[cos(t), sin(t)]".into()), Provenance::Authored);
    state.highlight = Some(id);
    quiet(&mut state, "plot.add");
    assert_eq!(state.mode, Mode::Form);
    act(&mut state, Action::FormEdit(2, "12".to_string()));
    quiet(&mut state, "form.submit");
    assert_eq!(state.session.curves()[0].discrete, Some(12));
    for text in texts {
        let expr = parse(text, &ParseContext::default()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
        quiet(&mut state, "plot.add");
    }
    act(
        &mut state,
        Action::PlotResized {
            width: 500,
            height: 400,
        },
    );
    state
}

#[test]
fn trace_refuses_a_discrete_curve() {
    let mut state = plotted_after_dots(&[]);
    assert_eq!(state.plot.current, 0);
    quiet(&mut state, "plot.trace");
    assert!(!state.plot.trace);
    assert_eq!(status(&state), "Trace: not for discrete curves");
}

#[test]
fn switching_the_traced_curve_to_a_discrete_one_ends_the_trace() {
    let mut state = plotted_after_dots(&["x^2"]);
    assert_eq!(state.plot.current, 1);
    quiet(&mut state, "plot.trace");
    assert!(state.plot.trace);
    quiet(&mut state, "plot.cross_up");
    assert_eq!(state.plot.current, 0);
    assert!(!state.plot.trace);
}

#[test]
fn trace_needs_a_curve() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.clear");
    quiet(&mut state, "plot.trace");
    assert!(!state.plot.trace);
    assert_eq!(status(&state), "Trace: no curves");
}

#[test]
fn trace_toggles_and_esc_ends_it() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.trace");
    quiet(&mut state, "plot.trace");
    assert!(!state.plot.trace);
    quiet(&mut state, "plot.trace");
    quiet(&mut state, "plot.exit");
    assert!(!state.plot.trace);
}

// ---------------------------------------------------------------- delete

#[test]
fn delete_removes_the_current_curve_undoably() {
    let mut state = plotted(&["x^2", "x^3", "x^4"]);
    quiet(&mut state, "plot.next_curve");
    quiet(&mut state, "plot.next_curve");
    assert_eq!(state.plot.current, 1);
    quiet(&mut state, "plot.delete_curve");
    assert_eq!(state.session.curves().len(), 2);
    assert_eq!(
        state.session.curves()[1].expr,
        parse("x^4", &ParseContext::default()).unwrap()
    );
    assert_eq!(state.plot.current, 1);
    quiet(&mut state, "plot.delete_curve");
    assert_eq!(state.plot.current, 0);
    quiet(&mut state, "plot.delete_curve");
    assert!(state.session.curves().is_empty());
    assert!(!state.plot.trace);
    quiet(&mut state, "edit.undo");
    assert_eq!(state.session.curves().len(), 1);
}

#[test]
fn the_plot_keys_change_nothing_else() {
    let mut state = plotted(&["x^2"]);
    let entries = state.session.entries().len();
    for id in [
        "plot.zoom_in",
        "plot.cross_right",
        "plot.center",
        "plot.trace",
    ] {
        let effects = update(&mut state, &registry(), Action::Run(CommandId::new(id)));
        assert!(effects.iter().all(|e| !matches!(e, Effect::RunEngine(..))));
    }
    assert_eq!(state.session.entries().len(), entries);
    assert_eq!(state.mode, Mode::Plot);
}

// ---------------------------------------------------------------- clicks under overlays

#[test]
fn a_click_in_the_pane_leaves_an_open_form_alone() {
    // Under the options form a click changes nothing: no mode change, no cross move.
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "plot.options");
    assert_eq!(state.mode, Mode::Form);
    act(&mut state, Action::PlotSetCross { x: -2.0, y: 3.0 });
    assert_eq!(state.mode, Mode::Form);
    assert!(state.form.is_some());
    assert_cross(&state, 1.0, 1.0);
}

#[test]
fn a_click_leaves_the_palette_and_the_menu_alone_too() {
    let mut state = plotted(&["x^2"]);
    for (open, mode) in [("palette.open", Mode::Palette), ("menu.open", Mode::Menu)] {
        // A click on the menu bar opens it from Plot; `menu.open` is not a Plot-mode command.
        if open == "menu.open" {
            act(&mut state, Action::OpenMenu);
        } else {
            quiet(&mut state, open);
        }
        act(&mut state, Action::PlotSetCross { x: -2.0, y: 3.0 });
        assert_eq!(state.mode, mode, "{open}");
        assert_cross(&state, 1.0, 1.0);
        let close = if open == "palette.open" {
            "palette.close"
        } else {
            "menu.close"
        };
        quiet(&mut state, close);
    }
}

#[test]
fn the_palette_undo_and_quit_work_in_plot_mode() {
    let mut state = plotted(&["x^2"]);
    quiet(&mut state, "palette.open");
    assert_eq!(state.mode, Mode::Palette);
    quiet(&mut state, "palette.close");
    assert_eq!(state.mode, Mode::Plot);
    quiet(&mut state, "edit.undo");
    assert!(state.session.curves().is_empty());
    quiet(&mut state, "edit.redo");
    assert_eq!(state.session.curves().len(), 1);
    let reg = registry();
    for id in ["palette.open", "edit.undo", "edit.redo", "app.quit"] {
        let spec = reg.get(id).expect(id);
        assert!(spec.modes.contains(&Mode::Plot), "{id}");
    }
}

// ---------------------------------------------------------------- guards

fn finite_cross(state: &AppState) -> bool {
    state.plot.cross.iter().all(|c| c.is_finite())
}

#[test]
fn a_zero_sized_pane_counts_as_one_pixel() {
    let mut state = plotted(&["x^2"]);
    act(
        &mut state,
        Action::PlotResized {
            width: 0,
            height: 0,
        },
    );
    assert_eq!(state.plot.pane, (1, 1));
    for key in ["plot.cross_right", "plot.cross_up_far"] {
        quiet(&mut state, key);
        assert!(finite_cross(&state), "{key}: {:?}", state.plot.cross);
    }
    quiet(&mut state, "plot.trace");
    quiet(&mut state, "plot.cross_left");
    assert!(finite_cross(&state), "{:?}", state.plot.cross);
}

#[test]
fn a_zero_sized_pane_traces_a_parametric_curve_finitely() {
    let mut state = plotted(&["[cos(t), sin(t)]"]);
    act(
        &mut state,
        Action::PlotResized {
            width: 0,
            height: 300,
        },
    );
    quiet(&mut state, "plot.trace");
    quiet(&mut state, "plot.cross_right");
    assert!(state.plot.trace_t.is_finite());
    assert!(finite_cross(&state), "{:?}", state.plot.cross);
}

#[test]
fn a_non_finite_click_is_ignored() {
    let mut state = plotted(&["x^2"]);
    let before = state.plot.cross;
    act(
        &mut state,
        Action::PlotSetCross {
            x: f64::NAN,
            y: 1.0,
        },
    );
    act(
        &mut state,
        Action::PlotSetCross {
            x: 1.0,
            y: f64::INFINITY,
        },
    );
    assert_eq!(state.plot.cross, before);
}

#[test]
fn a_pan_or_zoom_to_an_unusable_view_keeps_the_view() {
    let mut state = plotted(&["x^2"]);
    let before = *state.session.plot_view();
    act(
        &mut state,
        Action::PlotPan {
            dx: f64::NAN,
            dy: 0.0,
        },
    );
    act(&mut state, Action::PlotPan { dx: 1e300, dy: 0.0 });
    act(&mut state, Action::PlotPan { dx: 1e17, dy: 0.0 });
    act(
        &mut state,
        Action::PlotZoomAt {
            x: 0.0,
            y: 0.0,
            factor: 1e-30,
        },
    );
    act(
        &mut state,
        Action::PlotZoomAt {
            x: 0.0,
            y: 0.0,
            factor: f64::INFINITY,
        },
    );
    assert_eq!(*state.session.plot_view(), before);
    assert!(state.session.plot_view().is_usable());
}

#[test]
fn zoom_keys_stop_before_the_view_becomes_unusable() {
    let mut state = plotted(&["x^2"]);
    for _ in 0..2000 {
        quiet(&mut state, "plot.zoom_in");
    }
    assert!(state.session.plot_view().is_usable());
    for _ in 0..4000 {
        quiet(&mut state, "plot.zoom_out");
    }
    assert!(state.session.plot_view().is_usable());
}
