//! The demo mode and its commands: starting a demo from the Help ▸ Demos submenu, the
//! playback keys, mode gating, and the mode transitions.

use std::path::PathBuf;

use acas_commands::{
    Action, AppState, CommandId, DemoPhase, DemoPlayback, DemoStatus, Effect, JobId, Mode,
    Registry, update,
};
use acas_engine::{EngineOutput, EngineResponse};
use acas_expr::parse_canonical;
use acas_expr::parser::parse;
use acas_session::{Provenance, Session};

fn registry() -> Registry {
    Registry::builtin()
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::Run(CommandId::new(id)))
}

fn start_demo(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::DemoStart(id.to_string()))
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn playing(state: &AppState) -> &DemoPlayback {
    let DemoStatus::Playing(playback) = &state.demo else {
        panic!("no demo is playing");
    };
    playback
}

fn results(texts: &[&str]) -> EngineResponse {
    Ok(EngineOutput {
        results: texts
            .iter()
            .map(|text| parse_canonical(text).expect("canonical"))
            .collect(),
        note: None,
        warning: None,
    })
}

fn done(state: &mut AppState, job: JobId, response: EngineResponse) -> Vec<Effect> {
    update(state, &registry(), Action::EngineDone(job, response))
}

/// The one `RunEngine` job in `effects`.
fn job(effects: &[Effect]) -> JobId {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::RunEngine(job, _) => Some(*job),
            _ => None,
        })
        .expect("a RunEngine effect")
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
    // Step 2, Simplify, starts an engine job.
    let effects = run(&mut state, "demo.enter");
    let first = job(&effects);
    assert_eq!(playing(&state).phase, DemoPhase::Running);
    done(&mut state, first, results(&["5*x"]));
    // Step 3, Expand, starts another job.
    let effects = run(&mut state, "demo.enter");
    let second = job(&effects);
    done(&mut state, second, results(&["a^2 + 2*a*b + b^2"]));
    // Next on the last step finishes the demo.
    let effects = run(&mut state, "demo.enter");
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.mode, Mode::Home, "finishing leaves the Demo mode");
    assert_eq!(state.session.entries().len(), 5);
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
    let effects = run(&mut state, "demo.all");
    let first = job(&effects);
    assert!(playing(&state).all);
    // All advances on each answer: Expand's job starts, then the demo finishes.
    let effects = done(&mut state, first, results(&["5*x"]));
    let second = job(&effects);
    let effects = done(&mut state, second, results(&["a^2 + 2*a*b + b^2"]));
    assert!(effects.is_empty(), "the last step starts no job");
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.session.entries().len(), 5);
}

#[test]
fn the_demo_commands_are_refused_outside_demo_mode() {
    let mut state = AppState::new();
    for id in ["demo.enter", "demo.all", "demo.escape"] {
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
    let effects = done(&mut state, first, results(&["5*x"]));
    let second = job(&effects);
    done(&mut state, second, results(&["a^2 + 2*a*b + b^2"]));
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
