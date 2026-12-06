//! A running engine job (implementation-plan P6.7a; ADR 0027 §2, §12; derive-reference check
//! 24): while a job runs the app is busy, a second engine command is refused, navigation and the
//! building commands keep working, and `Esc` cancels the job — Derive's `Aborted`, nothing
//! appended, the source entry still highlighted.

use acas_commands::{Action, AppState, CommandId, Effect, JobId, Mode, Registry, update};
use acas_engine::{EngineError, EngineOutput, EngineRequest, EngineResponse};
use acas_expr::parse_canonical;
use acas_expr::parser::parse;
use acas_session::Provenance;

/// A state with `texts` authored as #1, #2, …, the last one highlighted.
fn with_entries(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &state.session.parse_context()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

/// Runs the command `id`. A math command opens its form (ADR 0027 §5), which is submitted at
/// once with its defaults, as `X Enter` would: the effects are the submit's.
fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    let effects = update(state, &Registry::builtin(), Action::Run(CommandId::new(id)));
    if state.mode == Mode::Form && !id.starts_with("form.") {
        return update(
            state,
            &Registry::builtin(),
            Action::Run(CommandId::new("form.submit")),
        );
    }
    effects
}

fn done(state: &mut AppState, job: JobId, response: EngineResponse) -> Vec<Effect> {
    update(
        state,
        &Registry::builtin(),
        Action::EngineDone(job, response),
    )
}

/// The one engine job in `effects`.
fn job(effects: Vec<Effect>) -> (JobId, EngineRequest) {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(job, request)]) => (job, request),
        other => panic!("expected one engine job: {other:?}"),
    }
}

fn results(texts: &[&str]) -> EngineResponse {
    Ok(EngineOutput {
        results: texts
            .iter()
            .map(|t| parse_canonical(t).unwrap_or_else(|e| panic!("{t}: {e:?}")))
            .collect(),
        note: None,
    })
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

const BUSY: &str = "computing… (Esc cancels)";

// ---------------------------------------------------------------- busy

#[test]
fn a_new_state_is_not_busy() {
    assert!(!AppState::new().busy());
}

#[test]
fn a_running_job_makes_the_app_busy_until_its_answer() {
    let mut state = with_entries(&["x + x"]);
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    assert!(state.busy());
    done(&mut state, id, results(&["2*x"]));
    assert!(!state.busy());
}

#[test]
fn an_error_or_a_missing_engine_ends_the_busy_state() {
    let mut state = with_entries(&["x + x"]);
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, Err(EngineError::Timeout));
    assert!(!state.busy());
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineUnavailable(id, "no worker".into()),
    );
    assert!(!state.busy());
}

#[test]
fn every_engine_command_is_refused_while_busy() {
    for command in [
        "algebra.simplify",
        "algebra.expand",
        "algebra.factor",
        "algebra.approximate",
        "algebra.solve",
        "entry.reevaluate",
    ] {
        let mut state = with_entries(&["x^2 - 1 = 0"]);
        let (first, _) = job(run(&mut state, "algebra.check"));
        assert!(run(&mut state, command).is_empty(), "{command}");
        assert_eq!(status(&state), BUSY, "{command}");
        assert!(state.busy());
        done(&mut state, first, results(&["false"]));
        assert_eq!(
            state.session.entries().len(),
            2,
            "{command}: only the first job's result"
        );
    }
}

#[test]
fn a_trailing_equals_is_refused_while_busy_and_keeps_the_line() {
    let mut state = with_entries(&["x + x"]);
    job(run(&mut state, "algebra.simplify"));
    state.mode = Mode::Author;
    state.author = "38*42 =".into();
    assert!(run(&mut state, "author.accept").is_empty());
    assert_eq!(status(&state), BUSY);
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.author, "38*42 =");
}

#[test]
fn navigation_typing_and_building_commands_work_while_busy() {
    let mut state = with_entries(&["x^2", "x + x"]);
    job(run(&mut state, "algebra.simplify"));
    run(&mut state, "nav.prev");
    assert_eq!(state.highlighted_position(), Some(1));
    assert!(
        run(&mut state, "calculus.diff").is_empty(),
        "a building command needs no engine"
    );
    assert_eq!(state.session.entries().len(), 3);
    state.mode = Mode::Author;
    state.author = "y".into();
    run(&mut state, "author.accept");
    assert_eq!(state.session.entries().len(), 4);
    assert!(state.busy(), "still computing");
}

// ---------------------------------------------------------------- cancel (Esc)

#[test]
fn esc_in_home_cancels_the_running_job() {
    let mut state = with_entries(&["1001!"]);
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    assert_eq!(
        run(&mut state, "job.cancel"),
        vec![Effect::CancelEngine(id)]
    );
    assert!(state.busy(), "busy until the engine answers");
}

#[test]
fn esc_in_select_cancels_the_running_job_first() {
    // ADR 0027 §12: a running job is cancelled before Select is left.
    let mut state = with_entries(&["1001! + 1"]);
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(
        run(&mut state, "select.exit"),
        vec![Effect::CancelEngine(id)]
    );
    assert_eq!(state.mode, Mode::Select, "Select is left by the next Esc");
}

#[test]
fn esc_with_nothing_running_does_nothing() {
    let mut state = with_entries(&["x"]);
    assert!(run(&mut state, "job.cancel").is_empty());
    assert_eq!(status(&state), "typed");
    run(&mut state, "select.start");
    assert!(run(&mut state, "select.exit").is_empty());
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn a_cancelled_job_says_aborted_appends_nothing_and_keeps_the_highlight() {
    // derive-reference check 24: Derive shows `Aborted` and appends nothing.
    let mut state = with_entries(&["x", "1001!"]);
    let source = state.highlight;
    let (id, _) = job(run(&mut state, "algebra.simplify"));
    run(&mut state, "job.cancel");
    done(&mut state, id, Err(EngineError::Cancelled));
    assert!(!state.busy());
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(state.highlight, source);
    assert_eq!(status(&state), "Simplify(#2): aborted");
}
