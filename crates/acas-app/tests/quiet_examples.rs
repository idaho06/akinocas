//! The bundled demos and library examples read as written: none of them draws a warning about
//! its input or about a surprising answer, run on the real engine.

mod engine_jobs;
use engine_jobs::drain;

use acas_commands::library;
use acas_commands::{
    Action, AppState, Catalog, CommandId, DemoStatus, Item, Library, MessageKind, Registry, update,
};
use acas_engine::Engine;
use acas_symplex::SymplexEngine;

/// A part of each warning a student is shown.
const WARNINGS: [&str; 8] = [
    "did you mean",
    "is one name",
    "is not a function",
    "(`zoo`)",
    "(`nan`)",
    "the integrand is not defined",
    "the real root is",
    "solve holds for general",
];

struct Harness {
    registry: Registry,
    engine: SymplexEngine,
}

impl Harness {
    fn new() -> Self {
        let engine = SymplexEngine::new();
        Self {
            registry: Registry::builtin().restricted_to(&engine.capabilities()),
            engine,
        }
    }

    /// Applies `action` and runs the engine jobs it leads to.
    fn act(&mut self, state: &mut AppState, action: Action) {
        let effects = update(state, &self.registry, action);
        drain(state, &self.registry, &mut self.engine, effects);
    }
}

/// Notes the warning the status line shows, if it shows one of [`WARNINGS`].
fn note_warning(state: &AppState, from: &str, wrong: &mut Vec<String>) {
    if let Some(message) = &state.message
        && WARNINGS.iter().any(|part| message.text.contains(part))
    {
        wrong.push(format!("{from}: {}", message.text));
    }
}

#[test]
fn no_library_example_draws_a_warning() {
    let mut harness = Harness::new();
    let mut wrong = Vec::new();
    let mut count = 0;
    for topic in Library::embedded().expect("the catalog decodes").topics() {
        for item in &topic.items {
            let Item::Entry { example, plot, .. } = item else {
                continue;
            };
            for line in example.iter().chain(plot) {
                let mut state = AppState::new();
                library::load(&mut state, topic).expect("the topic loads");
                state.author = line.to_string();
                let accept = Action::Run(CommandId::new("author.accept_simplify"));
                harness.act(&mut state, accept);
                note_warning(&state, line, &mut wrong);
                count += 1;
            }
        }
    }
    assert!(count > 0, "no example ran");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_demo_step_draws_a_warning() {
    let mut harness = Harness::new();
    let mut wrong = Vec::new();
    for demo in Catalog::embedded().expect("the demos decode").demos() {
        let mut state = AppState::new();
        harness.act(&mut state, Action::DemoStart(demo.id.clone()));
        // The playback runs each step as the app does, with the step's own arguments.
        for (number, step) in demo.steps.iter().enumerate() {
            if number > 0 {
                harness.act(&mut state, Action::Run(CommandId::new("demo.next")));
            }
            let from = format!("{} step {}: {}", demo.id, number + 1, step.input);
            let DemoStatus::Playing(playback) = &state.demo else {
                panic!("{from}: the demo is not playing");
            };
            assert_eq!(playback.step, number, "{from}");
            let failed = state
                .message
                .as_ref()
                .is_some_and(|message| message.kind == MessageKind::Error);
            if failed != step.expected_error {
                wrong.push(format!("{from}: {:?}", state.message));
            }
            note_warning(&state, &from, &mut wrong);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
