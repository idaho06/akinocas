//! The embedded library catalog against the real engine, in the default character mode: each
//! topic's entries go into a clean session, every example gives its expected result under
//! Simplify or Approximate and also answers under Approximate, every degree example gives its
//! result in degree mode, and every plot adds a curve.

use std::collections::VecDeque;

use acas_commands::{
    Action, AppState, CommandId, Effect, Item, Library, MessageKind, Registry, Setting, Topic,
    update,
};
use acas_engine::{CancelToken, Engine};
use acas_expr::parser::parse;
use acas_expr::{parse_canonical, print_canonical};
use acas_session::{AngleUnit, Provenance};
use acas_symplex::SymplexEngine;

const SIMPLIFY: &str = "algebra.simplify";
const APPROXIMATE: &str = "algebra.approximate";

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

    /// Applies `action` and runs the engine jobs it leads to until none is left.
    fn act(&mut self, state: &mut AppState, action: Action) {
        let mut queue: VecDeque<Effect> = update(state, &self.registry, action).into();
        while let Some(effect) = queue.pop_front() {
            if let Effect::RunEngine(job, request) = effect {
                let response = self.engine.run(&request, &CancelToken::new());
                queue.extend(update(
                    state,
                    &self.registry,
                    Action::EngineDone(job, response),
                ));
            }
        }
    }

    fn command(&mut self, state: &mut AppState, id: &str) {
        self.act(state, Action::Run(CommandId::new(id)));
    }

    /// Appends `text` to a session holding the topic's entries and highlights it.
    fn load(&self, topic: &Topic, text: &str) -> Result<AppState, String> {
        let mut state = AppState::new();
        for item in &topic.items {
            if let Item::Entry { expr, .. } = item {
                state
                    .session
                    .append(expr.clone(), None, Provenance::Authored);
            }
        }
        let expr = parse(text, &state.session.parse_context())
            .map_err(|error| format!("{text}: {error}"))?;
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
        Ok(state)
    }

    /// The canonical text of what command `id` makes of `text`, with `digits` typed into its
    /// form when given, in the angle unit `angles`.
    fn result(
        &mut self,
        topic: &Topic,
        text: &str,
        id: &str,
        digits: Option<&str>,
        angles: AngleUnit,
    ) -> Result<String, String> {
        let mut state = self.load(topic, text)?;
        self.act(&mut state, Action::SetSetting(Setting::Angles(angles)));
        let before = state.session.entries().len();
        self.command(&mut state, id);
        if let Some(digits) = digits {
            let field = state
                .form
                .as_ref()
                .and_then(|form| form.fields.iter().position(|f| f.name == "digits"))
                .ok_or_else(|| format!("{text}: no digits field"))?;
            self.act(&mut state, Action::FormEdit(field, digits.to_string()));
        }
        self.command(&mut state, "form.submit");
        let failed = state
            .message
            .as_ref()
            .filter(|message| message.kind == MessageKind::Error);
        if let Some(message) = failed {
            return Err(format!("{text}: {}", message.text));
        }
        match &state.session.entries()[before..] {
            [entry] => Ok(print_canonical(entry.expr().expect("an expression"))),
            new => Err(format!("{text}: {} results", new.len())),
        }
    }

    /// Plots `text`, submitting the range form of a parametric curve.
    fn plot(&mut self, topic: &Topic, text: &str) -> Result<(), String> {
        let mut state = self.load(topic, text)?;
        self.command(&mut state, "plot.add");
        if state.form.is_some() {
            self.command(&mut state, "form.submit");
        }
        if state.session.curves().is_empty() {
            let message = state.message.map(|message| message.text);
            return Err(format!("plot {text}: no curve ({message:?})"));
        }
        Ok(())
    }
}

/// The canonical text of an expected result, as results are printed.
fn canonical(text: &str) -> String {
    print_canonical(&parse_canonical(text).expect("the expected result parses"))
}

/// Runs `check` on every entry of the catalog and reports all the failures at once; `check`
/// returns how many cases it ran.
fn for_each_entry(mut check: impl FnMut(&Topic, &Item, &mut Vec<String>) -> usize) {
    let library = Library::embedded().expect("the embedded catalog decodes");
    let mut wrong = Vec::new();
    let mut count = 0;
    for topic in library.topics() {
        for item in &topic.items {
            count += check(topic, item, &mut wrong);
        }
    }
    assert!(count > 0, "no case ran");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_example_gives_its_expected_result() {
    let mut harness = Harness::new();
    for_each_entry(|topic, item, wrong| {
        let Item::Entry {
            example: Some(example),
            expected: Some(expected),
            approximate,
            ..
        } = item
        else {
            return 0;
        };
        let (id, digits) = if *approximate {
            (APPROXIMATE, Some("6"))
        } else {
            (SIMPLIFY, None)
        };
        match harness.result(topic, example, id, digits, AngleUnit::Radian) {
            Ok(actual) if actual == canonical(expected) => {}
            Ok(actual) => wrong.push(format!(
                "{}: {example} gives {actual}, not {expected}",
                topic.id
            )),
            Err(error) => wrong.push(format!("{}: {error}", topic.id)),
        }
        1
    });
}

#[test]
fn every_example_answers_under_approximate() {
    let mut harness = Harness::new();
    for_each_entry(|topic, item, wrong| {
        let Item::Entry {
            example: Some(example),
            ..
        } = item
        else {
            return 0;
        };
        let reply = harness.result(topic, example, APPROXIMATE, Some("6"), AngleUnit::Radian);
        if let Err(error) = reply {
            wrong.push(format!("{}: {error}", topic.id));
        }
        1
    });
}

#[test]
fn every_degree_example_gives_its_expected_result() {
    let mut harness = Harness::new();
    for_each_entry(|topic, item, wrong| {
        let Item::Entry {
            degree_example: Some(example),
            degree_expected: Some(expected),
            ..
        } = item
        else {
            return 0;
        };
        match harness.result(topic, example, SIMPLIFY, None, AngleUnit::Degree) {
            Ok(actual) if actual == canonical(expected) => {}
            Ok(actual) => wrong.push(format!(
                "{}: in degrees {example} gives {actual}, not {expected}",
                topic.id
            )),
            Err(error) => wrong.push(format!("{}: {error}", topic.id)),
        }
        1
    });
}

#[test]
fn every_plot_adds_a_curve() {
    let mut harness = Harness::new();
    for_each_entry(|topic, item, wrong| {
        let Item::Entry {
            plot: Some(plot), ..
        } = item
        else {
            return 0;
        };
        if let Err(error) = harness.plot(topic, plot) {
            wrong.push(format!("{}: {error}", topic.id));
        }
        1
    });
}
