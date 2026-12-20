//! The embedded demo catalog against the real engine: every shipped step runs in a clean
//! default session through the playback controller — a command step gives its declared
//! expected result, an expected-error step errors, an input-only step appends its input — and
//! a demo appends to a session that already holds entries rather than replacing it.

use std::collections::VecDeque;

use acas_commands::demo;
use acas_commands::{
    Action, AppState, Catalog, DemoStatus, Effect, MessageKind, Registry, StepAction, update,
};
use acas_engine::{CancelToken, Engine};
use acas_expr::parser::parse;
use acas_expr::print_canonical;
use acas_session::{Body, Provenance, comment_edit_line};
use acas_symplex::SymplexEngine;

fn registry() -> Registry {
    Registry::builtin().restricted_to(&SymplexEngine::new().capabilities())
}

/// Runs the effects' engine jobs against the real engine, feeding each answer back through
/// update() — an All chain starts its next job from inside the EngineDone dispatch, so this
/// loops until no job is left.
fn drain(
    state: &mut AppState,
    registry: &Registry,
    engine: &mut SymplexEngine,
    effects: Vec<Effect>,
) {
    let mut queue: VecDeque<Effect> = effects.into();
    while let Some(effect) = queue.pop_front() {
        if let Effect::RunEngine(job, request) = effect {
            let response = engine.run(&request, &CancelToken::new());
            queue.extend(update(state, registry, Action::EngineDone(job, response)));
        }
    }
}

#[test]
fn every_shipped_step_gives_its_declared_result() {
    let registry = registry();
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    let mut engine = SymplexEngine::new();
    let mut wrong: Vec<String> = Vec::new();
    let mut count = 0;
    for demo in catalog.demos() {
        let mut state = AppState::new();
        // A step's input is appended by the call that starts it (start, next), so the mark
        // moves after each step's checks, before the next call.
        let mut mark = state.session.entries().len();
        let mut effects = demo::start(&mut state, &registry, demo.clone());
        for (index, step) in demo.steps.iter().enumerate() {
            count += 1;
            let where_ = format!("{} step {}", demo.id, index + 1);
            drain(
                &mut state,
                &registry,
                &mut engine,
                std::mem::take(&mut effects),
            );
            let new = &state.session.entries()[mark..];
            let results: Vec<_> = new
                .iter()
                .filter(|entry| matches!(entry.provenance, Provenance::Command { .. }))
                .collect();
            let actual: Vec<String> = results
                .iter()
                .map(|entry| print_canonical(entry.expr().expect("an expression")))
                .collect();
            if step.expected_error {
                let error = state
                    .message
                    .as_ref()
                    .is_some_and(|message| message.kind == MessageKind::Error);
                if !error {
                    wrong.push(format!("{where_}: expected an error, got {actual:?}"));
                }
            } else if matches!(step.action, StepAction::Comment) {
                // A comment step appends exactly one comment, which types back as the step's
                // input (shipped comment inputs have no leading space and no closing quote).
                match new {
                    [entry] => match &entry.body {
                        Body::Comment(stored) => {
                            let typed = comment_edit_line(stored, &state.session);
                            if typed != step.input.trim() {
                                wrong.push(format!(
                                    "{where_}: the comment types back as {typed:?}, not {:?}",
                                    step.input
                                ));
                            }
                        }
                        Body::Expr(_) => {
                            wrong.push(format!("{where_}: an expression, not a comment"))
                        }
                    },
                    _ => wrong.push(format!("{where_}: expected one new comment entry")),
                }
            } else if matches!(step.action, StepAction::Append) {
                let input = new
                    .iter()
                    .find(|entry| entry.provenance == Provenance::Authored);
                if new.len() != 1
                    || input.and_then(|entry| entry.input.as_deref()) != Some(step.input.as_str())
                {
                    wrong.push(format!("{where_}: the input was not appended as authored"));
                }
            } else {
                match &step.expected {
                    None => wrong.push(format!(
                        "{where_}: no expected result declared; the engine gave {actual:?}"
                    )),
                    Some(expected) => {
                        // Results compare as canonical text, as the engine's own golden tests
                        // do: a rational comes only from the engine, so its quotient text
                        // reparses to a division node and a structural comparison could never
                        // match it.
                        if results.len() != 1 {
                            wrong.push(format!("{where_}: expected one result, got {actual:?}"));
                        } else if print_canonical(results[0].expr().expect("an expression"))
                            != print_canonical(expected)
                        {
                            wrong.push(format!(
                                "{where_}: expected {}, the engine gave {}",
                                print_canonical(expected),
                                actual[0]
                            ));
                        }
                    }
                }
                let input = new
                    .iter()
                    .find(|entry| entry.provenance == Provenance::Authored);
                if input.and_then(|entry| entry.input.as_deref()) != Some(step.input.as_str()) {
                    wrong.push(format!("{where_}: the input entry is missing"));
                }
            }
            mark = state.session.entries().len();
            state.message = None;
            effects = demo::next(&mut state, &registry);
        }
        if !matches!(state.demo, DemoStatus::Inactive) {
            wrong.push(format!("{}: the demo did not finish", demo.id));
        }
    }
    assert!(count > 0, "the catalog has no steps");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_demo_appends_to_a_session_with_entries() {
    let registry = registry();
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    let demo = &catalog.demos()[0];
    let mut engine = SymplexEngine::new();
    let mut state = AppState::new();
    let first = state.session.append(
        parse("y", &state.session.parse_context()).expect("parses"),
        Some("y".to_string()),
        Provenance::Authored,
    );
    let second = state.session.append(
        parse("z := 2", &state.session.parse_context()).expect("parses"),
        Some("z := 2".to_string()),
        Provenance::Authored,
    );
    state.highlight = Some(second);
    let settings = state.session.settings().clone();
    let mark = state.session.entries().len();
    let effects = demo::start(&mut state, &registry, demo.clone());
    drain(&mut state, &registry, &mut engine, effects);
    let effects = demo::all(&mut state, &registry);
    drain(&mut state, &registry, &mut engine, effects);
    assert!(matches!(state.demo, DemoStatus::Inactive));
    // Each step appends its input, and each command step one result.
    let commands = demo
        .steps
        .iter()
        .filter(|step| matches!(step.action, StepAction::Command(_)))
        .count();
    assert_eq!(
        state.session.entries().len(),
        mark + demo.steps.len() + commands
    );
    assert_eq!(state.session.entries()[0].id, first);
    assert_eq!(state.session.entries()[1].id, second);
    assert_eq!(
        state.session.settings(),
        &settings,
        "the settings are untouched"
    );
}

#[test]
fn the_comments_demo_is_shipped() {
    let catalog = Catalog::embedded().expect("the embedded catalog decodes");
    let demo = catalog
        .demos()
        .iter()
        .find(|demo| demo.id == "comments")
        .expect("a comments demo");
    assert_eq!(demo.title, "Comments");
    let comments = demo
        .steps
        .iter()
        .filter(|step| matches!(step.action, StepAction::Comment))
        .count();
    assert!(comments >= 4, "only {comments} comment steps");
    // The first step is a calculation, so `#1` is a real entry for the first link.
    assert!(matches!(demo.steps[0].action, StepAction::Command(_)));
    // Links: some comment links to an entry (the walk above fails a link that does not resolve).
    assert!(
        demo.steps
            .iter()
            .any(|step| matches!(step.action, StepAction::Comment) && step.input.contains('#')),
        "no comment step links to an entry"
    );
}
