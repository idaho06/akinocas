//! A command on an entry takes the declarations and definitions above that entry; what acts at
//! the end of the session takes them all.

use acas_commands::{Action, AppState, CommandId, Effect, JobId, Mode, Registry, update};
use acas_engine::{Assumption, EngineOp, EngineOutput, EngineRequest};
use acas_expr::parser::parse;
use acas_expr::{parse_canonical, print_canonical};
use acas_session::Provenance;

/// A state with `texts` authored as #1, #2, …, entry `highlight` (1-based) highlighted.
fn with_entries(texts: &[&str], highlight: usize) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &state.session.parse_context()).expect("parses");
        state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
    }
    state.highlight = Some(state.session.entries()[highlight - 1].id);
    state
}

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &Registry::builtin(), action)
}

/// Runs the command `id`, submitting the form it opens with `submit`.
fn run_with(state: &mut AppState, id: &str, submit: &str) -> (JobId, EngineRequest) {
    let mut effects = act(state, Action::Run(CommandId::new(id)));
    if state.mode == Mode::Form {
        effects = act(state, Action::Run(CommandId::new(submit)));
    }
    job(effects)
}

fn simplify(state: &mut AppState) -> EngineRequest {
    run_with(state, "algebra.simplify", "form.submit").1
}

fn job(effects: Vec<Effect>) -> (JobId, EngineRequest) {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(job, request)]) => (job, request),
        other => panic!("expected one engine job: {other:?}"),
    }
}

/// The request's definitions, as `name := value` texts.
fn definitions(request: &EngineRequest) -> Vec<String> {
    request
        .env
        .defs
        .iter()
        .map(|def| {
            format!(
                "{} := {}",
                print_canonical(&def.target),
                print_canonical(&def.value)
            )
        })
        .collect()
}

fn assumptions(texts: &[&str]) -> Vec<Assumption> {
    texts
        .iter()
        .map(|text| Assumption::parse(text).expect("assumption"))
        .collect()
}

const SESSION: &[&str] = &[
    "a := 1",
    "x :∈ Real (0, inf)",
    "a + x",
    "a := 2",
    "x :∈ Real (-inf, 0)",
    "f(t) := t^2",
    "a + x",
];

#[test]
fn a_command_takes_what_is_above_its_entry() {
    let request = simplify(&mut with_entries(SESSION, 3));
    assert_eq!(definitions(&request), ["a := 1"]);
    assert_eq!(request.settings.assumptions, assumptions(&["x > 0"]));
    let request = simplify(&mut with_entries(SESSION, 7));
    assert_eq!(definitions(&request), ["a := 2", "f(t) := t^2"]);
    assert_eq!(request.settings.assumptions, assumptions(&["x < 0"]));
}

#[test]
fn moving_the_entry_down_changes_what_it_takes() {
    let mut state = with_entries(&["a + x", "a := 3", "x :∈ Real (0, inf)"], 1);
    let request = simplify(&mut with_entries(&["a + x", "a := 3"], 1));
    assert!(definitions(&request).is_empty());
    act(&mut state, Action::Run(CommandId::new("entry.move_down")));
    act(&mut state, Action::Run(CommandId::new("entry.move_down")));
    let request = simplify(&mut state);
    assert_eq!(definitions(&request), ["a := 3"]);
    assert_eq!(request.settings.assumptions, assumptions(&["x > 0"]));
}

#[test]
fn run_and_simplify_keeps_the_entry_of_the_command() {
    let mut state = with_entries(&["a := 1", "a*(x + 1)", "a := 2"], 2);
    let (id, request) = run_with(&mut state, "algebra.expand", "form.submit_simplify");
    assert_eq!(definitions(&request), ["a := 1"]);
    let response = Ok(EngineOutput {
        results: vec![parse_canonical("x + 1").expect("canonical")],
        note: None,
        warning: None,
    });
    let (_, chained) = job(act(&mut state, Action::EngineDone(id, response)));
    assert!(matches!(chained.op, EngineOp::Simplify { .. }));
    assert_eq!(definitions(&chained), ["a := 1"]);
}

#[test]
fn a_trailing_equals_takes_the_whole_session() {
    let mut state = with_entries(SESSION, 3);
    state.author = "a + x =".to_string();
    state.mode = Mode::Author;
    let (_, request) = job(act(
        &mut state,
        Action::Run(CommandId::new("author.accept")),
    ));
    assert_eq!(definitions(&request), ["a := 2", "f(t) := t^2"]);
    assert_eq!(request.settings.assumptions, assumptions(&["x < 0"]));
}

/// The expressions of the curves `P` adds on entry `highlight`.
fn curves(texts: &[&str], highlight: usize) -> Vec<String> {
    let mut state = with_entries(texts, highlight);
    let effects = act(&mut state, Action::Run(CommandId::new("plot.add")));
    assert!(effects.is_empty(), "{effects:?}");
    state
        .session
        .curves()
        .iter()
        .map(|curve| print_canonical(&curve.expr))
        .collect()
}

#[test]
fn a_plot_takes_the_definitions_above_its_entry() {
    let texts = ["f(t) := t^2", "f(x)", "f(t) := t^3", "f(x)"];
    assert_eq!(curves(&texts, 2), ["x^2"]);
    assert_eq!(curves(&texts, 4), ["x^3"]);
}

#[test]
fn a_plot_through_the_engine_takes_them_too() {
    let mut state = with_entries(&["a := 2", "a*x", "a := 5"], 2);
    state.prefs.simplify_first = true;
    let (id, request) = job(act(&mut state, Action::Run(CommandId::new("plot.add"))));
    assert_eq!(definitions(&request), ["a := 2"]);
    assert_eq!(print_canonical(request.op.expr()), "2*x");
    let response = Ok(EngineOutput {
        results: vec![parse_canonical("a*x").expect("canonical")],
        note: None,
        warning: None,
    });
    act(&mut state, Action::EngineDone(id, response));
    assert_eq!(print_canonical(&state.session.curves()[0].expr), "2*x");
}

#[test]
fn a_running_command_keeps_what_it_started_with() {
    for edit in ["entry.delete", "entry.move_down"] {
        let mut state = with_entries(&["a := 1", "a*(x + 1)", "a := 2", "x :∈ Real (0, inf)"], 2);
        let (id, _) = run_with(&mut state, "algebra.expand", "form.submit_simplify");
        act(&mut state, Action::Run(CommandId::new(edit)));
        let response = Ok(EngineOutput {
            results: vec![parse_canonical("a*x + a").expect("canonical")],
            note: None,
            warning: None,
        });
        let (_, chained) = job(act(&mut state, Action::EngineDone(id, response)));
        assert_eq!(definitions(&chained), ["a := 1"], "{edit}");
        assert!(chained.settings.assumptions.is_empty(), "{edit}");
    }
}

#[test]
fn a_running_plot_keeps_what_it_started_with() {
    let mut state = with_entries(&["a := 2", "a*x", "a := 5"], 2);
    state.prefs.simplify_first = true;
    let (id, _) = job(act(&mut state, Action::Run(CommandId::new("plot.add"))));
    act(&mut state, Action::Run(CommandId::new("entry.move_down")));
    let response = Ok(EngineOutput {
        results: vec![parse_canonical("a*x").expect("canonical")],
        note: None,
        warning: None,
    });
    act(&mut state, Action::EngineDone(id, response));
    assert_eq!(print_canonical(&state.session.curves()[0].expr), "2*x");
}

/// The domain of the first curve `P` adds on entry `highlight`.
fn domain(texts: &[&str], highlight: usize) -> Vec<String> {
    let mut state = with_entries(texts, highlight);
    act(&mut state, Action::Run(CommandId::new("plot.add")));
    let curve = &state.session.curves()[0];
    curve.domain.iter().map(print_canonical).collect()
}

#[test]
fn a_plot_takes_the_range_declared_above_its_entry() {
    let texts = [
        "x^2",
        "x :∈ Real (0, inf)",
        "x^2",
        "x :∈ Real (-1, 3]",
        "x^2",
        "x :∈ Real",
        "x^2",
    ];
    assert!(domain(&texts, 1).is_empty());
    assert_eq!(domain(&texts, 3), ["x > 0"]);
    assert_eq!(domain(&texts, 5), ["x > -1", "x <= 3"]);
    assert!(domain(&texts, 7).is_empty());
}

#[test]
fn a_plot_takes_only_the_ranges_of_its_own_variables() {
    let declared = ["x :∈ Real (0, inf)", "y :∈ Real [0, inf)", "x^2"];
    assert_eq!(domain(&declared, 3), ["x > 0"]);
    let both = ["x :∈ Real (0, inf)", "y :∈ Real [0, inf)", "x^2 + y^2 = 9"];
    assert_eq!(domain(&both, 3), ["x > 0", "y >= 0"]);
    let solved = ["x :∈ Real (0, inf)", "y :∈ Real [0, inf)", "y = x^2"];
    assert_eq!(domain(&solved, 3), ["x > 0", "y >= 0"]);
    let constant = ["x :∈ Real (0, inf)", "y = 5"];
    assert_eq!(domain(&constant, 2), ["x > 0"]);
}

#[test]
fn the_same_expression_with_another_range_is_another_curve() {
    let mut state = with_entries(&["x^2", "x :∈ Real (0, inf)"], 1);
    act(&mut state, Action::Run(CommandId::new("plot.add")));
    act(&mut state, Action::Run(CommandId::new("plot.exit")));
    act(&mut state, Action::Run(CommandId::new("entry.move_down")));
    act(&mut state, Action::Run(CommandId::new("plot.add")));
    act(&mut state, Action::Run(CommandId::new("plot.exit")));
    act(&mut state, Action::Run(CommandId::new("plot.add")));
    assert_eq!(state.session.curves().len(), 2);
}

#[test]
fn a_plot_through_the_engine_takes_the_range_it_started_with() {
    let mut state = with_entries(&["x :∈ Real (0, inf)", "x^2", "x :∈ Real (-inf, 0)"], 2);
    state.prefs.simplify_first = true;
    let (id, _) = job(act(&mut state, Action::Run(CommandId::new("plot.add"))));
    act(&mut state, Action::Run(CommandId::new("entry.move_down")));
    let response = Ok(EngineOutput {
        results: vec![parse_canonical("x^2").expect("canonical")],
        note: None,
        warning: None,
    });
    act(&mut state, Action::EngineDone(id, response));
    let texts: Vec<String> = state.session.curves()[0]
        .domain
        .iter()
        .map(print_canonical)
        .collect();
    assert_eq!(texts, ["x > 0"]);
}
