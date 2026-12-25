//! Declare ▸ Variable… with a Range: the Interval choice's last option (`r`) reads the Bounds
//! field, `(1, inf)`, with the declaration parser, so the form accepts what a typed
//! `b :∈ Real (1, inf)` does. Bounds are used only for Range; a bad bound is an error on the
//! Bounds field and the form stays open. The form shows a name's current Range, and the engine
//! gets one assumption per finite end.

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, update};
use acas_engine::{Assumption, EngineRequest, VarDomain};
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Name, parse_canonical};
use acas_session::Provenance;

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &Registry::builtin(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn field_index(state: &AppState, name: &str) -> usize {
    let form = state.form.as_ref().expect("a form is open");
    form.fields
        .iter()
        .position(|f| f.name == name)
        .unwrap_or_else(|| panic!("no field {name}"))
}

fn edit(state: &mut AppState, name: &str, text: &str) {
    let index = field_index(state, name);
    act(state, Action::FormEdit(index, text.to_string()));
}

fn text(state: &AppState, name: &str) -> String {
    let form = state.form.as_ref().expect("a form is open");
    form.fields[field_index(state, name)].text.clone()
}

fn error(state: &AppState, name: &str) -> Option<String> {
    let form = state.form.as_ref().expect("a form is open");
    form.fields[field_index(state, name)].error.clone()
}

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn last_expr(state: &AppState) -> Expr {
    state
        .session
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("an expression entry")
}

/// Fills the form: the name, the domain letter, the interval letter and the bounds, no submit.
fn fill(state: &mut AppState, name: &str, domain: &str, interval: &str, bounds: &str) {
    run(state, "declare.variable");
    edit(state, "name", name);
    edit(state, "domain", domain);
    edit(state, "interval", interval);
    edit(state, "bounds", bounds);
}

/// Declares through the form with the Range choice and `bounds`.
fn declare_range(state: &mut AppState, name: &str, domain: &str, bounds: &str) {
    fill(state, name, domain, "r", bounds);
    run(state, "form.submit");
}

fn job(effects: Vec<Effect>) -> EngineRequest {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(_, request)]) => request,
        other => panic!("expected one engine job: {other:?}"),
    }
}

#[test]
fn the_bounds_field_starts_with_an_example_and_follows_the_interval() {
    let mut state = AppState::new();
    run(&mut state, "declare.variable");
    assert_eq!(text(&state, "interval"), "All");
    assert_eq!(text(&state, "bounds"), "(0, inf)");
    edit(&mut state, "interval", "r");
    assert_eq!(text(&state, "interval"), "Range");
}

#[test]
fn a_range_declares_its_bounds() {
    for (domain, bounds, expected) in [
        ("r", "(1, inf)", "b :∈ Real (1, inf)"),
        ("r", "[1, ∞)", "b :∈ Real [1, inf)"),
        ("r", "(-inf, 5]", "b :∈ Real (-inf, 5]"),
        ("r", "(-1/2, 3)", "b :∈ Real (-1/2, 3)"),
        ("r", "[0.5, 2.5]", "b :∈ Real [0.5, 2.5]"),
        ("i", "[1, inf)", "b :∈ Integer [1, inf)"),
        // Bounds that are one of the five intervals are stored as those.
        ("r", "(0, inf)", "b :∈ Real (0, inf)"),
        ("r", "(-inf, 0]", "b :∈ Real (-inf, 0]"),
        ("r", "(-inf, inf)", "b :∈ Real"),
    ] {
        let mut state = AppState::new();
        declare_range(&mut state, "b", domain, bounds);
        assert_eq!(state.mode, Mode::Home, "{bounds}");
        assert_eq!(last_expr(&state), typed(expected), "{bounds}");
    }
}

#[test]
fn a_range_is_one_undo_step_and_highlighted() {
    let mut state = AppState::new();
    declare_range(&mut state, "b", "r", "(1, inf)");
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.highlighted_position(), Some(1));
    assert!(state.session.undo());
    assert!(state.session.entries().is_empty());
}

#[test]
fn the_bounds_are_ignored_unless_the_interval_is_range() {
    let mut state = AppState::new();
    fill(&mut state, "x", "r", "p", "not a bound at all");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(last_expr(&state), typed("x :∈ Real (0, inf)"));
}

#[test]
fn a_bad_bound_is_refused_on_the_bounds_field() {
    for bounds in [
        "(a, 2)",
        "(1, 0)",
        "(1, 1)",
        "[1, inf]",
        "(1 + 1, 3)",
        "1, 2",
        "(1, 2, 3)",
        "",
    ] {
        let mut state = AppState::new();
        fill(&mut state, "b", "r", "r", bounds);
        assert!(run(&mut state, "form.submit").is_empty(), "{bounds}");
        assert_eq!(state.mode, Mode::Form, "{bounds}");
        assert_eq!(
            error(&state, "bounds"),
            Some("an interval like (1, inf)".to_string()),
            "{bounds}"
        );
        assert!(state.session.entries().is_empty(), "{bounds}");
    }
}

#[test]
fn complex_takes_no_range() {
    let mut state = AppState::new();
    fill(&mut state, "z", "c", "r", "(1, inf)");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(
        error(&state, "interval"),
        Some("Complex takes no interval".to_string())
    );
}

#[test]
fn the_form_shows_a_names_current_range() {
    let mut state = AppState::new();
    declare_range(&mut state, "b", "r", "(1, inf)");
    declare_range(&mut state, "n", "i", "[-1/2, 7)");
    run(&mut state, "declare.variable");
    edit(&mut state, "name", "b");
    assert_eq!(text(&state, "domain"), "Real");
    assert_eq!(text(&state, "interval"), "Range");
    assert_eq!(text(&state, "bounds"), "(1, inf)");
    edit(&mut state, "name", "n");
    assert_eq!(text(&state, "domain"), "Integer");
    assert_eq!(text(&state, "interval"), "Range");
    assert_eq!(text(&state, "bounds"), "[-1/2, 7)");
    // A name without a declaration, or declared with one of the five intervals, has the example.
    edit(&mut state, "name", "y");
    assert_eq!(text(&state, "interval"), "All");
    assert_eq!(text(&state, "bounds"), "(0, inf)");
}

#[test]
fn the_engine_gets_one_assumption_per_finite_end() {
    let mut state = AppState::new();
    let expr = parse("abs(b)", &state.session.parse_context()).expect("parses");
    state
        .session
        .append(expr, Some("abs(b)".to_string()), Provenance::Authored);
    declare_range(&mut state, "b", "r", "(1, 5]");
    run(&mut state, "nav.first");
    run(&mut state, "entry.move_down");
    run(&mut state, "algebra.simplify");
    let request = job(run(&mut state, "form.submit"));
    let bound = |text: &str| parse_canonical(text).expect("a number");
    assert_eq!(
        request.settings.assumptions,
        [
            Assumption {
                var: Name::new("b"),
                domain: VarDomain::Above {
                    bound: bound("1"),
                    closed: false,
                },
            },
            Assumption {
                var: Name::new("b"),
                domain: VarDomain::Below {
                    bound: bound("5"),
                    closed: true,
                },
            },
        ]
    );
}
