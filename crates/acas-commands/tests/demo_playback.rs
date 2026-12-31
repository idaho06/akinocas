//! Demo playback: the step runner and the Next/All/Stop state machine, driven headlessly —
//! the controls directly, engine completions through `update()`'s `EngineDone` path.

mod common;
use common::*;

use acas_commands::demo;
use acas_commands::{AppState, Catalog, Demo, DemoPhase, DemoStatus, Effect, MessageKind};
use acas_engine::{EngineError, EngineOutput, EngineResponse};
use acas_expr::parse_canonical;
use acas_expr::parser::{ParseContext, parse, parse_input};
use acas_session::Provenance;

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

/// One building-command step: synchronous, no engine job.
const DIFF_STEP: &str = r#"
input = "x^2"
action = "calculus.diff"
explanation = "A derivative."
"#;

/// An error step: the input does not parse.
const ERROR_STEP: &str = r#"
input = "(1"
explanation = "Broken on purpose."
expected_error = true
"#;

/// A demo source with the given steps' fields.
fn source(steps: &[&str]) -> String {
    let mut text = String::from(
        "\n[demo]\nformat = 1\nid = \"basics\"\ntitle = \"Basics\"\ndescription = \"First steps.\"\n",
    );
    for step in steps {
        text.push_str("\n[[demo.steps]]\n");
        text.push_str(step);
    }
    text
}

fn load(steps: &[&str]) -> Demo {
    Catalog::decode(&[&source(steps)], &registry())
        .expect("the demo decodes")
        .demos()[0]
        .clone()
}

/// Start playing the demo with `steps`.
fn play(state: &mut AppState, steps: &[&str]) -> Vec<Effect> {
    demo::start(state, &registry(), load(steps))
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

#[test]
fn an_input_only_step_appends_and_waits() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[APPEND_STEP]);
    assert!(effects.is_empty());
    assert_eq!(state.session.entries().len(), 1);
    let entry = &state.session.entries()[0];
    assert_eq!(entry.provenance, Provenance::Authored);
    assert_eq!(entry.input.as_deref(), Some("a + b"));
    assert_eq!(state.highlight, Some(entry.id));
    let playback = playing(&state);
    assert_eq!(playback.step, 0);
    assert_eq!(playback.phase, DemoPhase::Waiting);
    assert!(!playback.all);
    assert_eq!(playback.job, None);
    assert!(!state.busy(), "Waiting is not busy");
    assert!(state.message.is_none());
}

/// One comment step.
const COMMENT_STEP: &str = r#"
input = '"A **note** on the entry'
explanation = "A comment."
"#;

/// One comment step that links to entry 1.
const LINK_STEP: &str = r#"
input = '"see #1'
explanation = "A link."
"#;

/// One comment step that links to an entry that does not exist.
const MISSING_LINK_STEP: &str = r#"
input = '"see #9'
explanation = "A broken link."
"#;

#[test]
fn a_comment_step_appends_a_comment_and_waits() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[COMMENT_STEP]);
    assert!(effects.is_empty());
    assert_eq!(state.session.entries().len(), 1);
    let entry = &state.session.entries()[0];
    assert_eq!(
        entry.body,
        acas_session::Body::Comment("A **note** on the entry".to_string())
    );
    assert_eq!(state.highlight, Some(entry.id));
    let playback = playing(&state);
    assert_eq!(playback.phase, DemoPhase::Waiting);
    assert_eq!(playback.job, None);
    assert!(!state.busy());
    assert!(state.message.is_none());
}

#[test]
fn a_link_in_a_comment_step_is_stored_as_the_entry_id() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP, LINK_STEP]);
    let first = state.session.entries()[0].id;
    demo::next(&mut state, &registry());
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(
        state.session.entries()[1].body,
        acas_session::Body::Comment(format!("see #{{{}}}", first.0))
    );
    assert!(state.message.is_none());
}

#[test]
fn a_comment_step_with_a_missing_link_fails_and_appends_nothing() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP, MISSING_LINK_STEP]);
    demo::next(&mut state, &registry());
    assert_eq!(state.session.entries().len(), 1, "no comment was appended");
    assert!(status(&state).contains("no entry #9"), "{}", status(&state));
    let message = state.message.as_ref().expect("a message");
    assert_eq!(message.kind, MessageKind::Error);
    assert_eq!(playing(&state).phase, DemoPhase::Waiting);
}

#[test]
fn an_all_runs_through_comment_steps() {
    let mut state = AppState::new();
    play(
        &mut state,
        &[APPEND_STEP, COMMENT_STEP, LINK_STEP, COMMENT_STEP],
    );
    let effects = demo::all(&mut state, &registry());
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.session.entries().len(), 4);
}

#[test]
fn a_comment_step_is_one_undo_step_and_keeps_the_old_entries() {
    let mut state = AppState::new();
    let expr = parse("a + b", &ParseContext::default()).expect("parses");
    let old = state
        .session
        .append(expr, Some("a + b".to_string()), Provenance::Authored);
    state.highlight = Some(old);
    play(&mut state, &[COMMENT_STEP]);
    assert_eq!(state.session.entries().len(), 2);
    assert!(state.session.undo());
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.session.entries()[0].id, old);
}

#[test]
fn a_second_start_is_refused_while_a_demo_is_playing() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP]);
    let effects = play(&mut state, &[APPEND_STEP]);
    assert!(effects.is_empty());
    assert_eq!(status(&state), "a demo is already playing");
    assert_eq!(playing(&state).step, 0);
    assert_eq!(state.session.entries().len(), 1, "nothing new was appended");
}

#[test]
fn a_start_is_refused_while_an_engine_job_runs() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP]);
    job(&effects);
    let effects = play(&mut state, &[APPEND_STEP]);
    assert!(effects.is_empty());
    assert_eq!(status(&state), "computing… (Esc cancels)");
    assert_eq!(playing(&state).phase, DemoPhase::Running);
    assert_eq!(
        state.session.entries().len(),
        1,
        "the second demo appended nothing"
    );
}

#[test]
fn an_engine_step_appends_its_input_and_starts_a_job() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP]);
    let job = job(&effects);
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.session.entries()[0].provenance, Provenance::Authored);
    assert!(state.busy());
    let playback = playing(&state);
    assert_eq!(playback.phase, DemoPhase::Running);
    assert_eq!(playback.job, Some(job));
}

#[test]
fn an_engine_completion_appends_the_result_and_waits() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP]);
    let job = job(&effects);
    let input = state.session.entries()[0].id;
    let effects = done(&mut state, job, results(&["5*x"]));
    assert!(effects.is_empty());
    assert_eq!(state.session.entries().len(), 2);
    let result = &state.session.entries()[1];
    match &result.provenance {
        Provenance::Command {
            command, inputs, ..
        } => {
            assert_eq!(command, "algebra.simplify");
            assert_eq!(inputs, &vec![input]);
        }
        other => panic!("unexpected provenance: {other:?}"),
    }
    assert_eq!(state.highlight, Some(result.id));
    let playback = playing(&state);
    assert_eq!(playback.phase, DemoPhase::Waiting);
    assert_eq!(playback.job, None);
    assert!(!state.busy(), "Waiting is not busy");
    assert!(matches!(state.demo, DemoStatus::Playing(_)));
}

#[test]
fn a_next_is_refused_while_running() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP, APPEND_STEP]);
    job(&effects);
    let effects = demo::next(&mut state, &registry());
    assert!(effects.is_empty());
    assert_eq!(status(&state), "computing… (Esc cancels)");
    let playback = playing(&state);
    assert_eq!(playback.step, 0);
    assert_eq!(playback.phase, DemoPhase::Running);
}

#[test]
fn a_next_advances_one_step() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP, SIMPLIFY_STEP, APPEND_STEP]);
    let effects = demo::next(&mut state, &registry());
    let job = job(&effects);
    assert_eq!(playing(&state).step, 1);
    assert_eq!(playing(&state).phase, DemoPhase::Running);
    assert_eq!(
        state.session.entries().len(),
        2,
        "the step's input was appended"
    );
    done(&mut state, job, results(&["5*x"]));
    assert_eq!(playing(&state).phase, DemoPhase::Waiting);
    assert_eq!(playing(&state).step, 1, "manual mode waits after each step");
    let effects = demo::next(&mut state, &registry());
    assert!(effects.is_empty(), "an input-only step starts no job");
    assert_eq!(playing(&state).step, 2);
    assert_eq!(playing(&state).phase, DemoPhase::Waiting);
    assert_eq!(state.session.entries().len(), 4);
}

#[test]
fn a_next_on_the_last_step_finishes() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP]);
    let effects = demo::next(&mut state, &registry());
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.session.entries().len(), 1, "the entries remain");
}

#[test]
fn an_all_while_running_takes_effect_on_completion() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP, APPEND_STEP]);
    let job = job(&effects);
    let effects = demo::all(&mut state, &registry());
    assert!(effects.is_empty(), "All defers while a job runs");
    let playback = playing(&state);
    assert!(playback.all);
    assert_eq!(playback.phase, DemoPhase::Running);
    let effects = done(&mut state, job, results(&["5*x"]));
    assert!(effects.is_empty(), "the remaining step is input-only");
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.session.entries().len(), 3);
}

#[test]
fn an_all_from_waiting_runs_the_remaining_steps() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP, SIMPLIFY_STEP, APPEND_STEP]);
    let effects = demo::all(&mut state, &registry());
    let job = job(&effects);
    let playback = playing(&state);
    assert!(playback.all);
    assert_eq!(playback.step, 1);
    assert_eq!(playback.phase, DemoPhase::Running);
    let effects = done(&mut state, job, results(&["5*x"]));
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
    assert_eq!(state.session.entries().len(), 4);
}

#[test]
fn an_all_at_the_last_step_finishes() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP, APPEND_STEP]);
    demo::next(&mut state, &registry());
    assert_eq!(playing(&state).step, 1);
    let effects = demo::all(&mut state, &registry());
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo finished");
}

#[test]
fn a_stop_while_waiting_keeps_the_entries() {
    let mut state = AppState::new();
    play(&mut state, &[APPEND_STEP, APPEND_STEP]);
    demo::next(&mut state, &registry());
    let effects = demo::stop(&mut state);
    assert!(effects.is_empty());
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo stopped");
    assert_eq!(state.session.entries().len(), 2);
}

#[test]
fn a_stop_while_running_cancels_the_job() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP]);
    let job = job(&effects);
    let effects = demo::stop(&mut state);
    assert_eq!(effects, vec![Effect::CancelEngine(job)]);
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(status(&state), "Demo stopped");
    // The cancelled job's late answer goes through the ordinary path only.
    done(&mut state, job, Err(EngineError::Cancelled));
    assert!(matches!(state.demo, DemoStatus::Inactive));
    assert_eq!(
        state.session.entries().len(),
        1,
        "a cancelled job appends no result"
    );
    assert!(status(&state).contains("aborted"));
}

#[test]
fn a_late_reply_does_not_advance_a_new_demo() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP]);
    let old_job = job(&effects);
    demo::stop(&mut state);
    done(&mut state, old_job, Err(EngineError::Cancelled));
    // A new demo starts once the old job has answered.
    play(&mut state, &[APPEND_STEP, SIMPLIFY_STEP]);
    let effects = demo::next(&mut state, &registry());
    let new_job = job(&effects);
    assert_ne!(old_job, new_job);
    let entries = state.session.entries().len();
    let effects = done(&mut state, old_job, results(&["5*x"]));
    assert!(effects.is_empty());
    assert_eq!(
        state.session.entries().len(),
        entries,
        "the stale reply appended nothing"
    );
    let playback = playing(&state);
    assert_eq!(playback.job, Some(new_job));
    assert_eq!(playback.phase, DemoPhase::Running);
}

#[test]
fn an_error_step_waits_and_pauses_all() {
    let mut state = AppState::new();
    let parse_error = parse_input("(1", &state.session.parse_context())
        .expect_err("the input does not parse")
        .to_string();
    play(&mut state, &[APPEND_STEP, ERROR_STEP, APPEND_STEP]);
    let effects = demo::all(&mut state, &registry());
    assert!(effects.is_empty(), "the error needs no engine job");
    let playback = playing(&state);
    assert_eq!(playback.step, 1);
    assert_eq!(playback.phase, DemoPhase::Waiting);
    assert!(!playback.all, "All pauses at the error");
    let message = state.message.as_ref().expect("the error is shown");
    assert_eq!(message.kind, MessageKind::Error);
    assert_eq!(message.text, parse_error);
    assert_eq!(
        state.session.entries().len(),
        1,
        "the failing step appended nothing"
    );
    // Next moves past the error.
    let effects = demo::next(&mut state, &registry());
    assert!(effects.is_empty());
    assert_eq!(playing(&state).step, 2);
    assert_eq!(state.session.entries().len(), 2);
}

#[test]
fn an_unexpected_engine_error_also_waits() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[SIMPLIFY_STEP, APPEND_STEP]);
    let job = job(&effects);
    demo::all(&mut state, &registry());
    let effects = done(
        &mut state,
        job,
        Err(EngineError::Math("division by zero".to_string().into())),
    );
    assert!(effects.is_empty());
    let playback = playing(&state);
    assert_eq!(playback.phase, DemoPhase::Waiting);
    assert_eq!(playback.step, 0);
    assert!(!playback.all, "All pauses at the error");
    let message = state.message.as_ref().expect("the error is shown");
    assert_eq!(message.kind, MessageKind::Error);
    assert!(message.text.contains("math error: division by zero"));
    // Next moves on.
    demo::next(&mut state, &registry());
    assert_eq!(playing(&state).step, 1);
}

#[test]
fn a_building_command_completes_synchronously() {
    let mut state = AppState::new();
    let effects = play(&mut state, &[DIFF_STEP]);
    assert!(
        effects.is_empty(),
        "a building command starts no engine job"
    );
    assert_eq!(state.session.entries().len(), 2);
    match &state.session.entries()[1].provenance {
        Provenance::Command { command, .. } => assert_eq!(command, "calculus.diff"),
        other => panic!("unexpected provenance: {other:?}"),
    }
    assert_eq!(playing(&state).phase, DemoPhase::Waiting);
    assert!(!state.busy());
}

#[test]
fn the_session_and_its_undo_history_are_preserved() {
    let mut state = AppState::new();
    let expr = parse("a + b", &ParseContext::default()).expect("parses");
    let old = state
        .session
        .append(expr, Some("a + b".to_string()), Provenance::Authored);
    state.highlight = Some(old);
    play(&mut state, &[APPEND_STEP]);
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(
        state.session.entries()[0].id,
        old,
        "the old entry is untouched"
    );
    assert!(state.session.undo(), "the demo's entry is one undo step");
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.session.entries()[0].id, old);
}

#[test]
fn the_controls_are_no_ops_while_inactive() {
    let mut state = AppState::new();
    assert!(demo::next(&mut state, &registry()).is_empty());
    assert!(demo::all(&mut state, &registry()).is_empty());
    assert!(demo::stop(&mut state).is_empty());
    assert!(state.message.is_none());
    assert!(matches!(state.demo, DemoStatus::Inactive));
}
