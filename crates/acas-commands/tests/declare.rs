//! Session ▸ Declare variable… (implementation-plan P9.8c; ADR 0031 §7; derive-reference checks
//! 44–47). The form follows Derive's three prompts: the variable, then Value / Integer / Real /
//! Complex (Real first), then the interval All / Positive / Negative / nonpoSitive / nonneGative
//! (All first), with Derive's letters; a Value field for Value. Nonscalar and Interval with
//! bounds are not offered (ADR 0031 §7). The variable starts as the highlighted entry's
//! preferred variable (P), and the domain and interval show that name's current declaration,
//! also after the name is edited (check 46). Submit appends the declaration entry — or, for
//! Value, the definition `name := value` (check 44) — as one undo step, highlighted, back to the
//! mode the form came from. The engine gets the session's assumptions, and a command on a
//! declaration entry is refused (P).

use acas_commands::{
    Action, AppState, ArgKind, CommandId, Effect, FieldKind, Mode, Registry, update,
};
use acas_engine::{Assumption, EngineRequest, VarDomain};
use acas_expr::build::*;
use acas_expr::parser::parse;
use acas_expr::{Expr, Name};
use acas_session::Provenance;

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &Registry::builtin(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn with_entry(text: &str) -> AppState {
    let mut state = AppState::new();
    let expr = parse(text, &state.session.parse_context()).expect("parses");
    let id = state
        .session
        .append(expr, Some(text.to_string()), Provenance::Authored);
    state.highlight = Some(id);
    state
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

fn options(state: &AppState, name: &str) -> Vec<(String, char)> {
    let form = state.form.as_ref().expect("a form is open");
    match &form.fields[field_index(state, name)].kind {
        FieldKind::Arg(ArgKind::Choice { options, .. }) => options
            .iter()
            .map(|o| (o.label.clone(), o.letter))
            .collect(),
        other => panic!("{name} is not a choice: {other:?}"),
    }
}

/// Declares through the form: the name, then the domain and interval letters.
fn declare_via_form(state: &mut AppState, name: &str, domain: &str, interval: &str) {
    run(state, "session.declare");
    edit(state, "name", name);
    edit(state, "domain", domain);
    edit(state, "interval", interval);
    run(state, "form.submit");
}

fn last_expr(state: &AppState) -> Expr {
    state
        .session
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("an expression entry")
}

fn job(effects: Vec<Effect>) -> EngineRequest {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(_, request)]) => request,
        other => panic!("expected one engine job: {other:?}"),
    }
}

// ---------------------------------------------------------------- the form

#[test]
fn declare_variable_is_available_and_nothing_is_greyed_any_more() {
    let registry = Registry::builtin();
    assert!(registry.is_available("session.declare"));
    assert!(registry.iter().all(|spec| spec.available));
}

#[test]
fn the_form_has_derives_prompts_and_letters() {
    let mut state = with_entry("abs(y)");
    assert!(run(&mut state, "session.declare").is_empty());
    assert_eq!(state.mode, Mode::Form);
    let form = state.form.as_ref().unwrap();
    let fields: Vec<(String, String)> = form
        .fields
        .iter()
        .map(|f| (f.name.clone(), f.label.clone()))
        .collect();
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        fields,
        [
            pair("name", "Variable"),
            pair("domain", "Domain"),
            pair("interval", "Interval"),
            pair("value", "Value"),
        ]
    );
    // The highlighted entry's preferred variable; no declaration yet: Real, All.
    assert_eq!(text(&state, "name"), "y");
    assert_eq!(text(&state, "domain"), "Real");
    assert_eq!(text(&state, "interval"), "All");
    let o = |pairs: &[(&str, char)]| -> Vec<(String, char)> {
        pairs.iter().map(|(l, c)| (l.to_string(), *c)).collect()
    };
    assert_eq!(
        options(&state, "domain"),
        o(&[
            ("Value", 'v'),
            ("Integer", 'i'),
            ("Real", 'r'),
            ("Complex", 'c')
        ])
    );
    assert_eq!(
        options(&state, "interval"),
        o(&[
            ("All", 'a'),
            ("Positive", 'p'),
            ("Negative", 'n'),
            ("Nonpositive", 's'),
            ("Nonnegative", 'g'),
        ])
    );
}

#[test]
fn with_no_entry_the_name_starts_blank() {
    let mut state = AppState::new();
    run(&mut state, "session.declare");
    assert_eq!(text(&state, "name"), "");
}

// ---------------------------------------------------------------- submitting

#[test]
fn submitting_appends_the_declaration_as_one_undo_step() {
    let mut state = with_entry("abs(x)");
    declare_via_form(&mut state, "x", "r", "p");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.form, None);
    assert_eq!(last_expr(&state), declare("x", "real", "positive"));
    assert_eq!(state.highlighted_position(), Some(2));
    assert_eq!(state.session.assumptions(), ["x > 0"]);
    assert!(state.session.undo());
    assert_eq!(state.session.entries().len(), 1);
    assert!(state.session.assumptions().is_empty());
}

#[test]
fn derives_letters_pick_the_interval() {
    for (letter, interval) in [
        ("a", "all"),
        ("p", "positive"),
        ("n", "negative"),
        ("s", "nonpositive"),
        ("g", "nonnegative"),
    ] {
        let mut state = AppState::new();
        declare_via_form(&mut state, "x", "r", letter);
        assert_eq!(
            last_expr(&state),
            declare("x", "real", interval),
            "{letter}"
        );
    }
    let mut state = AppState::new();
    declare_via_form(&mut state, "n", "i", "a");
    assert_eq!(last_expr(&state), declare("n", "integer", "all"));
}

#[test]
fn a_multi_letter_name_is_one_name_in_character_mode() {
    // As on the left of `:=` (N7) and in a typed declaration.
    let mut state = AppState::new();
    declare_via_form(&mut state, "rate", "r", "p");
    assert_eq!(last_expr(&state), declare("rate", "real", "positive"));
}

#[test]
fn value_appends_a_definition() {
    // derive-reference check 44: Value appends `x := 5`.
    let mut state = AppState::new();
    run(&mut state, "session.declare");
    edit(&mut state, "name", "a");
    edit(&mut state, "domain", "v");
    edit(&mut state, "value", "5");
    run(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(last_expr(&state), define(sym("a"), int(5)));
}

#[test]
fn value_without_an_expression_is_refused() {
    let mut state = AppState::new();
    run(&mut state, "session.declare");
    edit(&mut state, "name", "a");
    edit(&mut state, "domain", "v");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(error(&state, "value"), Some("an expression".to_string()));
    assert!(state.session.entries().is_empty());
}

#[test]
fn a_bad_name_is_refused_on_its_field() {
    for name in ["", "x + 1", "pi", "2"] {
        let mut state = AppState::new();
        run(&mut state, "session.declare");
        edit(&mut state, "name", name);
        assert!(run(&mut state, "form.submit").is_empty(), "{name:?}");
        assert_eq!(state.mode, Mode::Form, "{name:?}");
        assert_eq!(
            error(&state, "name"),
            Some("a variable name".to_string()),
            "{name:?}"
        );
    }
}

#[test]
fn complex_takes_no_interval() {
    let mut state = AppState::new();
    run(&mut state, "session.declare");
    edit(&mut state, "name", "z");
    edit(&mut state, "domain", "c");
    edit(&mut state, "interval", "p");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(
        error(&state, "interval"),
        Some("Complex takes no interval".to_string())
    );
}

#[test]
fn the_form_shows_the_names_current_declaration() {
    // derive-reference check 46: after `x` is declared Positive, the form shows Positive.
    let mut state = AppState::new();
    declare_via_form(&mut state, "x", "r", "p");
    declare_via_form(&mut state, "n", "i", "a");
    run(&mut state, "session.declare");
    edit(&mut state, "name", "x");
    assert_eq!(text(&state, "domain"), "Real");
    assert_eq!(text(&state, "interval"), "Positive");
    edit(&mut state, "name", "n");
    assert_eq!(text(&state, "domain"), "Integer");
    assert_eq!(text(&state, "interval"), "All");
    edit(&mut state, "name", "y");
    assert_eq!(text(&state, "domain"), "Real");
    assert_eq!(text(&state, "interval"), "All");
}

// ---------------------------------------------------------------- the engine

#[test]
fn the_engine_gets_the_declared_assumptions() {
    let mut state = with_entry("abs(x)");
    declare_via_form(&mut state, "x", "r", "p");
    run(&mut state, "nav.first");
    run(&mut state, "algebra.simplify");
    let request = job(run(&mut state, "form.submit"));
    assert_eq!(
        request.settings.assumptions,
        [Assumption {
            var: Name::new("x"),
            domain: VarDomain::Positive,
        }]
    );
}

#[test]
fn a_command_on_a_declaration_is_refused() {
    let mut state = AppState::new();
    declare_via_form(&mut state, "x", "r", "p");
    run(&mut state, "algebra.simplify");
    let effects = run(&mut state, "form.submit");
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(
        state.status_text(&Registry::builtin()),
        "Simplify: a declaration has no value"
    );
}

// ---------------------------------------------------------------- greying, kept for later phases

#[test]
fn a_command_can_still_be_greyed() {
    // ADR 0031 (owner, 2026-12-08): the later-phase list is empty after 0.1.0's last command,
    // but the greying stays for later features.
    let registry = Registry::builtin().with_unavailable(&["algebra.check"]);
    assert!(!registry.is_available("algebra.check"));
    assert!(!registry.is_enabled("algebra.check", Mode::Home));
    let mut state = with_entry("1 = 1");
    update(
        &mut state,
        &registry,
        Action::Run(CommandId::new("algebra.check")),
    );
    assert_eq!(state.status_text(&registry), "Check: not available yet");
}
