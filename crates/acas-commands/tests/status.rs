//! The status line's contents: the mode, the
//! parse-relevant session settings, and the message or the highlighted entry's origin — with
//! whether that text is an error (a refusal, an engine error, a cancelled job) or not (an
//! origin, an engine note). The time part (computing… / Compute time) is the app's.

use acas_commands::{
    Action, AppState, CommandId, Effect, JobId, Mode, Registry, StatusLine, update,
};
use acas_engine::{EngineError, EngineOutput, EngineResponse};
use acas_expr::parse_canonical;
use acas_expr::parser::{ImplicitMul, InputMode, parse};
use acas_session::{AngleUnit, Domain, Provenance, SessionSettings};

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

/// Runs the command `id`. A math command opens its form, which is submitted at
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

fn done(state: &mut AppState, job: JobId, response: EngineResponse) {
    update(
        state,
        &Registry::builtin(),
        Action::EngineDone(job, response),
    );
}

/// The one engine job in `effects`.
fn job(effects: Vec<Effect>) -> JobId {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(job, _)]) => job,
        other => panic!("expected one engine job: {other:?}"),
    }
}

fn line(state: &AppState) -> StatusLine {
    state.status_line(&Registry::builtin())
}

fn note(texts: &[&str], note: &str) -> EngineResponse {
    Ok(EngineOutput {
        results: texts
            .iter()
            .map(|t| parse_canonical(t).expect("parses"))
            .collect(),
        note: Some(note.to_string().into()),
        warning: None,
    })
}

#[test]
fn a_new_state_shows_home_and_the_default_settings() {
    let line = line(&AppState::new());
    assert_eq!(line.mode, "HOME");
    assert_eq!(line.settings, "char · normal · real · rad");
    assert_eq!(line.text, "");
    assert!(!line.error);
}

#[test]
fn the_mode_is_named() {
    let mut state = with_entries(&["x + y"]);
    run(&mut state, "author.start");
    assert_eq!(line(&state).mode, "AUTHOR");
    run(&mut state, "author.cancel");
    run(&mut state, "select.start");
    assert_eq!(line(&state).mode, "SELECT");
}

#[test]
fn the_settings_show_as_they_change() {
    let mut state = AppState::new();
    state.session.set_settings(SessionSettings {
        input_mode: InputMode::Word,
        implicit_mul: ImplicitMul::Tight,
        domain: Domain::Complex,
        angle_unit: AngleUnit::Degree,
        assumptions: Vec::new(),
        ..Default::default()
    });
    assert_eq!(line(&state).settings, "word · tight · complex · deg");
}

#[test]
fn the_highlighted_entry_s_origin_is_no_error() {
    let state = with_entries(&["x"]);
    let line = line(&state);
    assert_eq!(line.text, "typed");
    assert!(!line.error);
    assert_eq!(line.text, state.status_text(&Registry::builtin()));
}

#[test]
fn a_refusal_is_an_error() {
    let mut state = AppState::new();
    run(&mut state, "algebra.simplify");
    let line = line(&state);
    assert_eq!(line.text, "Simplify: no entry highlighted");
    assert!(line.error);
}

#[test]
fn an_engine_error_and_an_aborted_job_are_errors() {
    let mut state = with_entries(&["9^9^9"]);
    let id = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, Err(EngineError::Timeout));
    assert_eq!(line(&state).text, "Simplify(#1): time limit exceeded");
    assert!(line(&state).error);
    let id = job(run(&mut state, "algebra.simplify"));
    run(&mut state, "job.cancel");
    done(&mut state, id, Err(EngineError::Cancelled));
    assert_eq!(line(&state).text, "Simplify(#1): aborted");
    assert!(line(&state).error);
}

#[test]
fn the_busy_refusal_is_an_error() {
    let mut state = with_entries(&["x + x"]);
    job(run(&mut state, "algebra.simplify"));
    run(&mut state, "algebra.expand");
    assert_eq!(line(&state).text, "computing… (Esc cancels)");
    assert!(line(&state).error);
}

#[test]
fn an_engine_note_is_no_error() {
    let mut state = with_entries(&["x^2 + 1 = 0"]);
    let id = job(run(&mut state, "algebra.solve"));
    done(&mut state, id, note(&[], "No solutions found"));
    let line = line(&state);
    assert_eq!(line.text, "No solutions found");
    assert!(!line.error);
}

/// An answer with `texts` as results and `warning` as its warning.
fn warned(texts: &[&str], warning: &str) -> EngineResponse {
    Ok(EngineOutput {
        results: texts
            .iter()
            .map(|t| parse_canonical(t).expect("parses"))
            .collect(),
        note: None,
        warning: Some(warning.to_string().into()),
    })
}

#[test]
fn an_engine_warning_is_a_warning_and_no_error() {
    let mut state = with_entries(&["int(x^n, x, a, b)"]);
    let id = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, warned(&["b - a"], "check the bounds"));
    let line = line(&state);
    assert_eq!(line.text, "check the bounds");
    assert!(line.warning);
    assert!(!line.error);
}

#[test]
fn an_info_or_an_error_is_no_warning() {
    let mut state = with_entries(&["x^2 + 1 = 0"]);
    let id = job(run(&mut state, "algebra.solve"));
    done(&mut state, id, note(&[], "No solutions found"));
    assert!(!line(&state).warning);
    let id = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, Err(EngineError::Timeout));
    assert!(!line(&state).warning);
    assert!(line(&state).error);
}

#[test]
fn a_warning_wins_over_a_note_of_the_same_answer() {
    let mut state = with_entries(&["x + 1"]);
    let id = job(run(&mut state, "algebra.simplify"));
    done(
        &mut state,
        id,
        Ok(EngineOutput {
            results: vec![parse_canonical("x + 1").expect("parses")],
            note: Some("a note".into()),
            warning: Some("a warning".into()),
        }),
    );
    let line = line(&state);
    assert_eq!(line.text, "a warning");
    assert!(line.warning);
}

#[test]
fn a_later_message_replaces_the_warning() {
    let mut state = with_entries(&["x + 1"]);
    let id = job(run(&mut state, "algebra.simplify"));
    done(&mut state, id, warned(&["x + 1"], "a warning"));
    run(&mut state, "edit.undo");
    let line = line(&state);
    assert!(!line.warning);
    assert_ne!(line.text, "a warning");
}

#[test]
fn nothing_to_undo_is_no_error() {
    let mut state = AppState::new();
    run(&mut state, "edit.undo");
    let line = line(&state);
    assert_eq!(line.text, "Nothing to undo");
    assert!(!line.error);
}

#[test]
fn the_mode_shows_while_a_message_is_up() {
    let mut state = AppState::new();
    run(&mut state, "algebra.simplify");
    assert_eq!(line(&state).mode, "HOME");
    assert_eq!(state.mode, Mode::Home);
}
