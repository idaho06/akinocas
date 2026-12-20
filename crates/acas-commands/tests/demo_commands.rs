//! The demo mode and its commands: starting a demo from the Help ▸ Demos submenu, the
//! playback keys, mode gating, and the mode transitions.

mod common;
use common::*;

use std::path::PathBuf;

use acas_commands::{
    Action, AppState, Catalog, CommandId, DemoControl, DemoPhase, DemoStatus, Effect, Mode,
    StepAction, update,
};
use acas_engine::{EngineOutput, EngineResponse};
use acas_expr::parser::parse;
use acas_session::{Provenance, Session};

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::Run(CommandId::new(id)))
}

fn start_demo(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::DemoStart(id.to_string()))
}

/// The current step's declared expected result as an engine response — shipped command steps
/// declare one, and the app's catalog test enforces it.
fn expected_result(state: &AppState) -> EngineResponse {
    let playback = playing(state);
    let expected = playback.demo.steps[playback.step]
        .expected
        .clone()
        .expect("a shipped command step declares expected");
    Ok(EngineOutput {
        results: vec![expected],
        note: None,
        warning: None,
    })
}

/// The bundled Algebra demo's step count and its entries after a full run: one input per step
/// plus one result per command step.
fn algebra_shape() -> (usize, usize) {
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    let demo = catalog
        .demos()
        .iter()
        .find(|demo| demo.id == "algebra")
        .expect("the algebra demo");
    let commands = demo
        .steps
        .iter()
        .filter(|step| matches!(step.action, StepAction::Command(_)))
        .count();
    (demo.steps.len(), demo.steps.len() + commands)
}

/// A session file's text, as the Open command's read answer carries it.
fn file_text() -> String {
    let mut session = Session::new();
    let expr = parse("y", &session.parse_context()).expect("parses");
    session.append(expr, None, Provenance::Authored);
    session.to_json().expect("serializes")
}

#[test]
fn demo_start_starts_the_demo_in_demo_mode() {
    let mut state = AppState::new();
    let effects = start_demo(&mut state, "algebra");
    assert!(effects.is_empty(), "the first step is input-only");
    assert_eq!(state.mode, Mode::Demo);
    let playback = playing(&state);
    assert_eq!(playback.demo.id, "algebra");
    assert_eq!(playback.step, 0);
    assert_eq!(
        state.session.entries().len(),
        1,
        "the definition step appended"
    );
}

#[test]
fn demo_start_with_an_unknown_id_sets_an_error() {
    let mut state = AppState::new();
    let effects = start_demo(&mut state, "no.such");
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(status(&state), "unknown demo no.such");
}

#[test]
fn demo_start_is_refused_while_an_engine_job_runs() {
    let mut state = AppState::new();
    let expr = parse("x + x", &state.session.parse_context()).expect("parses");
    let id = state
        .session
        .append(expr, Some("x + x".to_string()), Provenance::Authored);
    state.highlight = Some(id);
    run(&mut state, "algebra.simplify");
    let effects = run(&mut state, "form.submit");
    job(&effects);
    let effects = start_demo(&mut state, "algebra");
    assert!(effects.is_empty());
    assert_eq!(status(&state), "computing… (Esc cancels)");
    assert_eq!(state.mode, Mode::Home);
    assert!(matches!(state.demo, DemoStatus::Inactive));
}

#[test]
fn demo_start_is_refused_while_a_demo_is_playing() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    let effects = start_demo(&mut state, "algebra");
    assert!(effects.is_empty());
    assert_eq!(status(&state), "a demo is already playing");
    assert!(matches!(state.demo, DemoStatus::Playing(_)));
    assert_eq!(
        state.session.entries().len(),
        1,
        "the refused start appended nothing"
    );
}

#[test]
fn the_enter_key_advances_and_finishes_the_playback() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    // The first Enter starts step 2's engine job.
    let effects = run(&mut state, "demo.enter");
    let first = job(&effects);
    assert_eq!(playing(&state).phase, DemoPhase::Running);
    let response = expected_result(&state);
    done(&mut state, first, response);
    // Each further Enter advances one step, answering its job with the declared result, until
    // Enter on the last step finishes the demo.
    loop {
        let effects = run(&mut state, "demo.enter");
        if matches!(state.demo, DemoStatus::Inactive) {
            break;
        }
        if let Some(job) = job_opt(&effects) {
            let response = expected_result(&state);
            done(&mut state, job, response);
        }
    }
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.mode, Mode::Home, "finishing leaves the Demo mode");
    let (steps, entries) = algebra_shape();
    assert_eq!(state.session.entries().len(), entries, "{steps} steps");
}

#[test]
fn the_escape_key_stops_the_playback_and_cancels_the_job() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    let effects = run(&mut state, "demo.enter");
    let job = job(&effects);
    let effects = run(&mut state, "demo.escape");
    assert_eq!(effects, vec![Effect::CancelEngine(job)]);
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo stopped");
    assert_eq!(state.mode, Mode::Home, "stopping leaves the Demo mode");
}

#[test]
fn the_all_command_runs_the_remaining_steps() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    let mut effects = run(&mut state, "demo.all");
    assert!(playing(&state).all);
    // All chains the jobs: each answer starts the next step's job until the demo finishes.
    while let Some(job) = job_opt(&effects) {
        let response = expected_result(&state);
        effects = done(&mut state, job, response);
    }
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.mode, Mode::Home);
    let (_, entries) = algebra_shape();
    assert_eq!(state.session.entries().len(), entries);
}

#[test]
fn the_demo_commands_are_refused_outside_demo_mode() {
    let mut state = AppState::new();
    for id in [
        "demo.enter",
        "demo.next",
        "demo.all",
        "demo.escape",
        "demo.focus_next",
        "demo.focus_prev",
    ] {
        let effects = run(&mut state, id);
        assert!(effects.is_empty(), "{id}");
        assert!(
            status(&state).contains("not in HOME mode"),
            "{id}: {}",
            status(&state)
        );
    }
    assert!(matches!(state.demo, DemoStatus::Inactive));
}

#[test]
fn home_commands_run_in_demo_mode() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    assert_eq!(state.mode, Mode::Demo);
    let effects = run(&mut state, "view.zoom_in");
    assert!(effects.is_empty());
    assert_eq!(state.zoom, 1);
    assert!(state.message.is_none(), "no refusal: {}", status(&state));
}

#[test]
fn the_menu_enablement_during_playback() {
    let registry = registry();
    // The Demos submenu's greying is the app's — its values are not commands; the playback
    // commands and the Home commands keep their mode rules.
    assert!(registry.is_enabled("demo.enter", Mode::Demo));
    assert!(!registry.is_enabled("demo.enter", Mode::Home));
    assert!(
        registry.is_enabled("view.zoom_in", Mode::Demo),
        "Home commands stay enabled"
    );
    assert!(registry.is_enabled("session.save", Mode::Demo));
}

#[test]
fn the_demo_mode_gating() {
    let registry = registry();
    let runs = |id: &str, mode: Mode| registry.get(id).expect("known command").runs_in(mode);
    assert!(runs("demo.enter", Mode::Demo));
    assert!(!runs("demo.enter", Mode::Home));
    assert!(runs("view.zoom_in", Mode::Demo), "Demo inherits Home");
    assert!(runs("nav.next", Mode::Demo));
}

#[test]
fn a_menu_overlay_keeps_the_playback() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    let effects = run(&mut state, "demo.enter");
    job(&effects);
    update(&mut state, &registry(), Action::OpenMenu);
    assert_eq!(state.mode, Mode::Menu);
    assert_eq!(state.return_mode, Mode::Demo);
    assert!(matches!(state.demo, DemoStatus::Playing(_)));
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Demo);
    assert!(matches!(state.demo, DemoStatus::Playing(_)));
}

#[test]
fn finishing_while_a_menu_is_open_returns_home() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    let effects = run(&mut state, "demo.enter");
    let first = job(&effects);
    run(&mut state, "demo.all");
    update(&mut state, &registry(), Action::OpenMenu);
    assert_eq!(state.return_mode, Mode::Demo);
    // Answer every job with the menu open until the demo finishes.
    let response = expected_result(&state);
    let mut effects = done(&mut state, first, response);
    while let Some(job) = job_opt(&effects) {
        let response = expected_result(&state);
        effects = done(&mut state, job, response);
    }
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(
        state.return_mode,
        Mode::Home,
        "closing the menu must not return to a dead Demo mode"
    );
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn replacing_the_session_stops_the_demo() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    assert!(matches!(state.demo, DemoStatus::Playing(_)));
    update(
        &mut state,
        &registry(),
        Action::FileRead(PathBuf::from("/w/c.acas"), file_text()),
    );
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn the_status_line_shows_demo() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    assert_eq!(state.mode, Mode::Demo);
    assert_eq!(state.status_line(&registry()).mode, "DEMO");
}

#[test]
fn the_panel_selection_starts_at_next_and_tab_cycles_it() {
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    let focus = |state: &AppState| playing(state).focus;
    assert_eq!(
        focus(&state),
        DemoControl::Next,
        "Next is the default selection"
    );
    run(&mut state, "demo.focus_next");
    assert_eq!(focus(&state), DemoControl::All);
    run(&mut state, "demo.focus_next");
    assert_eq!(focus(&state), DemoControl::Stop);
    run(&mut state, "demo.focus_next");
    assert_eq!(focus(&state), DemoControl::Next, "Tab wraps around");
    run(&mut state, "demo.focus_prev");
    assert_eq!(focus(&state), DemoControl::Stop, "Shift+Tab goes back");
}

#[test]
fn enter_activates_the_selected_control() {
    // Enter on All runs the remaining steps instead of advancing one.
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    run(&mut state, "demo.focus_next");
    let effects = run(&mut state, "demo.enter");
    assert!(playing(&state).all, "Enter on All requests All");
    job(&effects);
    let effects = run(&mut state, "demo.escape");
    assert!(!effects.is_empty(), "stopping cancels the running job");
    assert!(matches!(state.demo, DemoStatus::Inactive));

    // Enter on Stop stops the playback.
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    run(&mut state, "demo.focus_next");
    run(&mut state, "demo.focus_next");
    let effects = run(&mut state, "demo.enter");
    assert!(effects.is_empty(), "nothing was running to cancel");
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo stopped");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn the_direct_shortcuts_select_their_control() {
    // N selects Next and advances one step, whatever the selection was.
    let mut state = AppState::new();
    start_demo(&mut state, "algebra");
    run(&mut state, "demo.focus_next");
    run(&mut state, "demo.focus_next");
    assert_eq!(playing(&state).focus, DemoControl::Stop);
    let effects = run(&mut state, "demo.next");
    assert_eq!(playing(&state).focus, DemoControl::Next, "N selects Next");
    let first = job(&effects);
    let response = expected_result(&state);
    done(&mut state, first, response);
    // A selects All and runs the remaining steps.
    let effects = run(&mut state, "demo.all");
    assert_eq!(playing(&state).focus, DemoControl::All, "A selects All");
    assert!(playing(&state).all);
    job(&effects);
}

// ---------------------------------------------------------------- mode changes

#[test]
fn a_command_that_enters_another_mode_stops_the_demo() {
    for (id, mode) in [
        ("author.start", Mode::Author),
        ("author.insert_entry", Mode::Author),
        ("select.start", Mode::Select),
        ("plot.add", Mode::Plot),
    ] {
        // The algebra demo's first step is an input alone: the playback waits.
        let mut state = AppState::new();
        start_demo(&mut state, "algebra");
        assert_eq!(state.mode, Mode::Demo, "{id}");
        if id == "plot.add" {
            let expr = parse("x^2", &state.session.parse_context()).expect("parses");
            let entry = state
                .session
                .append(expr, Some("x^2".into()), Provenance::Authored);
            state.highlight = Some(entry);
        }
        run(&mut state, id);
        assert_eq!(state.mode, mode, "{id}");
        assert!(matches!(state.demo, DemoStatus::Inactive), "{id}");
        // Back in the algebra window, a demo starts again.
        state.mode = Mode::Home;
        start_demo(&mut state, "algebra");
        assert!(matches!(state.demo, DemoStatus::Playing(_)), "{id}");
        assert_eq!(state.mode, Mode::Demo, "{id}");
    }
}

#[test]
fn a_mode_change_during_a_demo_step_cancels_its_job() {
    // The arithmetic demo's first step runs Simplify.
    let mut state = AppState::new();
    let effects = start_demo(&mut state, "arithmetic");
    job(&effects);
    assert!(state.busy());
    run(&mut state, "author.start");
    assert_eq!(state.mode, Mode::Author);
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert!(!state.busy(), "the step's job is cancelled");
}
