//! The demo mode and its commands: the chooser, the playback keys, mode gating, menu
//! enablement during playback, and the mode transitions.

use std::path::PathBuf;

use acas_commands::demo;
use acas_commands::{
    Action, AppState, Catalog, CommandId, DemoChooser, DemoPlayback, DemoStatus, Effect, JobId,
    Mode, Registry, update,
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

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

/// One input-only step.
const APPEND_STEP: &str = r#"
input = "a + b"
action = "append"
explanation = "An entry on its own."
"#;

/// One Simplify step: an engine job.
const SIMPLIFY_STEP: &str = r#"
input = "2*x + 3*x"
explanation = "Like terms combine."
"#;

/// A demo source with the given id and steps' fields.
fn source(id: &str, steps: &[&str]) -> String {
    let mut text = format!(
        "\n[demo]\nformat = 1\nid = \"{id}\"\ntitle = \"{id}\"\ndescription = \"A demo.\"\n"
    );
    for step in steps {
        text.push_str("\n[[demo.steps]]\n");
        text.push_str(step);
    }
    text
}

/// A catalog of the given `(id, steps)` demos.
fn catalog(demos: &[(&str, &[&str])]) -> Catalog {
    let sources: Vec<String> = demos.iter().map(|(id, steps)| source(id, steps)).collect();
    let refs: Vec<&str> = sources.iter().map(|source| source.as_str()).collect();
    Catalog::decode(&refs, &registry()).expect("the catalog decodes")
}

fn open(state: &mut AppState, catalog: &Catalog) -> Vec<Effect> {
    demo::open_catalog(state, catalog)
}

fn chooser(state: &AppState) -> &DemoChooser {
    let DemoStatus::Choosing(chooser) = &state.demo else {
        panic!("no chooser is open");
    };
    chooser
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
fn demo_open_opens_the_chooser_in_demo_mode() {
    let mut state = AppState::new();
    let effects = run(&mut state, "demo.open");
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Demo);
    let chooser = chooser(&state);
    assert_eq!(chooser.selected, 0);
    assert!(
        chooser.demos.iter().any(|demo| demo.id == "algebra"),
        "the embedded catalog"
    );
}

#[test]
fn demo_open_is_refused_while_an_engine_job_runs() {
    let mut state = AppState::new();
    let expr = parse("x + x", &state.session.parse_context()).expect("parses");
    let id = state
        .session
        .append(expr, Some("x + x".to_string()), Provenance::Authored);
    state.highlight = Some(id);
    run(&mut state, "algebra.simplify");
    let effects = run(&mut state, "form.submit");
    job(&effects);
    let effects = run(&mut state, "demo.open");
    assert!(effects.is_empty());
    assert_eq!(status(&state), "computing… (Esc cancels)");
    assert_eq!(state.mode, Mode::Home);
    assert!(matches!(state.demo, DemoStatus::Inactive));
}

#[test]
fn demo_open_is_refused_in_demo_mode() {
    let mut state = AppState::new();
    let catalog = catalog(&[("one", &[APPEND_STEP])]);
    open(&mut state, &catalog);
    assert_eq!(state.mode, Mode::Demo);
    let effects = run(&mut state, "demo.open");
    assert!(effects.is_empty());
    assert_eq!(status(&state), "Demos: not in DEMO mode");
    assert!(matches!(state.demo, DemoStatus::Choosing(_)));
}

#[test]
fn the_chooser_navigation_clamps() {
    let mut state = AppState::new();
    let catalog = catalog(&[
        ("one", &[APPEND_STEP]),
        ("two", &[APPEND_STEP]),
        ("three", &[APPEND_STEP]),
    ]);
    open(&mut state, &catalog);
    assert_eq!(chooser(&state).selected, 0);
    run(&mut state, "demo.up");
    assert_eq!(chooser(&state).selected, 0, "clamped at the first row");
    run(&mut state, "demo.down");
    assert_eq!(chooser(&state).selected, 1);
    run(&mut state, "demo.down");
    run(&mut state, "demo.down");
    assert_eq!(chooser(&state).selected, 2, "clamped at the last row");
    run(&mut state, "demo.up");
    assert_eq!(chooser(&state).selected, 1);
}

#[test]
fn the_chooser_enter_starts_the_selected_demo() {
    let mut state = AppState::new();
    let catalog = catalog(&[("one", &[APPEND_STEP]), ("two", &[APPEND_STEP])]);
    open(&mut state, &catalog);
    run(&mut state, "demo.down");
    let effects = run(&mut state, "demo.enter");
    assert!(effects.is_empty(), "an input-only first step starts no job");
    let playback = playing(&state);
    assert_eq!(playback.demo.id, "two");
    assert_eq!(playback.step, 0);
    assert_eq!(state.mode, Mode::Demo, "playback keeps the Demo mode");
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn the_chooser_escape_cancels_back_to_the_prior_mode() {
    let mut state = AppState::new();
    let catalog = catalog(&[("one", &[APPEND_STEP])]);
    open(&mut state, &catalog);
    let effects = run(&mut state, "demo.escape");
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(state.mode, Mode::Home);
    assert!(state.message.is_none());
}

#[test]
fn the_enter_key_advances_and_finishes_the_playback() {
    let mut state = AppState::new();
    let catalog = catalog(&[("one", &[APPEND_STEP])]);
    open(&mut state, &catalog);
    run(&mut state, "demo.enter");
    assert!(matches!(state.demo, DemoStatus::Playing(_)));
    let effects = run(&mut state, "demo.enter");
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.mode, Mode::Home, "finishing leaves the Demo mode");
}

#[test]
fn the_escape_key_stops_the_playback_and_cancels_the_job() {
    let mut state = AppState::new();
    let catalog = catalog(&[("one", &[SIMPLIFY_STEP])]);
    open(&mut state, &catalog);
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
    let catalog = catalog(&[("one", &[APPEND_STEP, SIMPLIFY_STEP, APPEND_STEP])]);
    open(&mut state, &catalog);
    run(&mut state, "demo.enter");
    let effects = run(&mut state, "demo.all");
    let job = job(&effects);
    let playback = playing(&state);
    assert!(playback.all);
    assert_eq!(playback.step, 1);
    done(&mut state, job, results(&["5*x"]));
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn the_demo_commands_are_refused_outside_demo_mode() {
    let mut state = AppState::new();
    for id in [
        "demo.up",
        "demo.down",
        "demo.enter",
        "demo.all",
        "demo.escape",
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
    let catalog = catalog(&[("one", &[APPEND_STEP])]);
    open(&mut state, &catalog);
    assert_eq!(state.mode, Mode::Demo);
    let effects = run(&mut state, "view.zoom_in");
    assert!(effects.is_empty());
    assert_eq!(state.zoom, 1);
    assert!(state.message.is_none(), "no refusal: {}", status(&state));
}

#[test]
fn the_menu_enablement_during_playback() {
    let registry = registry();
    assert!(
        !registry.is_enabled("demo.open", Mode::Demo),
        "Demos… is greyed while a demo is active"
    );
    assert!(
        registry.is_enabled("view.zoom_in", Mode::Demo),
        "Home commands stay enabled"
    );
    assert!(registry.is_enabled("session.save", Mode::Demo));
    assert!(registry.is_enabled("demo.enter", Mode::Demo));
    assert!(!registry.is_enabled("demo.enter", Mode::Home));
    assert!(registry.is_enabled("demo.open", Mode::Home));
}

#[test]
fn the_demo_mode_gating() {
    let registry = registry();
    let runs = |id: &str, mode: Mode| registry.get(id).expect("known command").runs_in(mode);
    assert!(runs("demo.open", Mode::Home));
    assert!(
        !runs("demo.open", Mode::Demo),
        "a second demo is refused in Demo mode"
    );
    assert!(runs("demo.enter", Mode::Demo));
    assert!(!runs("demo.enter", Mode::Home));
    assert!(runs("view.zoom_in", Mode::Demo), "Demo inherits Home");
    assert!(runs("nav.next", Mode::Demo));
}

#[test]
fn a_menu_overlay_keeps_the_playback() {
    let mut state = AppState::new();
    let catalog = catalog(&[("one", &[SIMPLIFY_STEP, APPEND_STEP])]);
    open(&mut state, &catalog);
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
    let catalog = catalog(&[("one", &[SIMPLIFY_STEP, APPEND_STEP])]);
    open(&mut state, &catalog);
    let effects = run(&mut state, "demo.enter");
    let job = job(&effects);
    run(&mut state, "demo.all");
    update(&mut state, &registry(), Action::OpenMenu);
    assert_eq!(state.return_mode, Mode::Demo);
    done(&mut state, job, results(&["5*x"]));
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
    let catalog = catalog(&[("one", &[APPEND_STEP])]);
    open(&mut state, &catalog);
    run(&mut state, "demo.enter");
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
    let catalog = catalog(&[("one", &[APPEND_STEP])]);
    open(&mut state, &catalog);
    assert_eq!(state.mode, Mode::Demo);
    assert_eq!(state.status_line(&registry()).mode, "DEMO");
}
