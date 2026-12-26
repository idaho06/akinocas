//! The bundled demos and library examples read as written: none of them draws a warning about
//! its input or about a surprising answer, typed into the author line and run on the real engine.

mod engine_jobs;
use engine_jobs::drain;

use acas_commands::library;
use acas_commands::{
    Action, AppState, Catalog, CommandId, Item, Library, Registry, StepAction, update,
};
use acas_engine::Engine;
use acas_symplex::SymplexEngine;

/// A part of each warning a student is shown.
const WARNINGS: [&str; 5] = [
    "did you mean",
    "(`zoo`)",
    "(`nan`)",
    "the integrand is not defined",
    "the real root is",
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

    /// Runs command `id` and the engine jobs it leads to, noting a warning it shows.
    fn command(&mut self, state: &mut AppState, id: &str, from: &str, wrong: &mut Vec<String>) {
        let effects = update(state, &self.registry, Action::Run(CommandId::new(id)));
        drain(state, &self.registry, &mut self.engine, effects);
        if let Some(message) = &state.message
            && WARNINGS.iter().any(|part| message.text.contains(part))
        {
            wrong.push(format!("{from}: {}", message.text));
        }
    }

    /// Accepts `line` from the author line with `command`.
    fn accept(&mut self, state: &mut AppState, command: &str, line: &str, wrong: &mut Vec<String>) {
        state.author = line.to_string();
        self.command(state, command, line, wrong);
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
                harness.accept(&mut state, "author.accept_simplify", line, &mut wrong);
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
    let mut count = 0;
    for demo in Catalog::embedded().expect("the demos decode").demos() {
        let mut state = AppState::new();
        for step in &demo.steps {
            if step.expected_error {
                continue;
            }
            harness.accept(&mut state, "author.accept", &step.input, &mut wrong);
            if let StepAction::Command(id) = &step.action {
                harness.command(&mut state, id.as_str(), &step.input, &mut wrong);
                if state.form.is_some() {
                    harness.command(&mut state, "form.submit", &step.input, &mut wrong);
                }
            }
            count += 1;
        }
    }
    assert!(count > 0, "no step ran");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
