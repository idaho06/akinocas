//! Declare ▸ Variable…. The form prompts for the variable, then
//! Value / Integer / Real / Complex (Real first), then the interval All / Positive / Negative /
//! nonpoSitive / nonneGative / Range (All first), with letters, then the Bounds of a
//! Range (its own file); a Value field for Value. Nonscalar is not offered. The variable starts as the highlighted
//! entry's preferred variable, and the domain and interval show that name's current
//! declaration, also after the name is edited. Submit appends the declaration entry — or, for
//! Value, the definition `name := value` — as one undo step, highlighted, back to the mode the
//! form came from. The engine gets the session's assumptions, and a command on a declaration
//! entry is refused.

use acas_commands::{
    Action, AppState, ArgKind, CommandId, Effect, FieldKind, Mode, Registry, update,
};
use acas_engine::{Assumption, EngineRequest, VarDomain};
use acas_expr::build::*;
use acas_expr::parser::parse;
use acas_expr::{Expr, Head, Name, parse_canonical, print_canonical};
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
    run(state, "declare.variable");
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
    assert!(registry.is_available("declare.variable"));
    assert!(registry.iter().all(|spec| spec.available));
}

#[test]
fn the_form_has_the_prompts_and_letters() {
    let mut state = with_entry("abs(y)");
    assert!(run(&mut state, "declare.variable").is_empty());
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
            pair("bounds", "Bounds"),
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
            ("Range", 'r'),
        ])
    );
}

#[test]
fn with_no_entry_the_name_starts_blank() {
    let mut state = AppState::new();
    run(&mut state, "declare.variable");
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
fn letters_pick_the_interval() {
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
    // As on the left of `:=` and in a typed declaration.
    let mut state = AppState::new();
    declare_via_form(&mut state, "rate", "r", "p");
    assert_eq!(last_expr(&state), declare("rate", "real", "positive"));
}

#[test]
fn value_appends_a_definition() {
    // Value appends `x := 5`.
    let mut state = AppState::new();
    run(&mut state, "declare.variable");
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
    run(&mut state, "declare.variable");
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
        run(&mut state, "declare.variable");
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
    run(&mut state, "declare.variable");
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
    // After `x` is declared Positive, the form shows Positive.
    let mut state = AppState::new();
    declare_via_form(&mut state, "x", "r", "p");
    declare_via_form(&mut state, "n", "i", "a");
    run(&mut state, "declare.variable");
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
    run(&mut state, "entry.move_down");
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

// ---------------------------------------------------------------- greying

#[test]
fn a_command_can_still_be_greyed() {
    // The built-in registry lists no unavailable commands, but the greying stays.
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

// ---------------------------------------------------------------- Function

#[test]
fn the_function_form_defines_a_function() {
    let mut state = AppState::new();
    run(&mut state, "declare.function");
    assert_eq!(state.mode, Mode::Form);
    let names: Vec<String> = state
        .form
        .as_ref()
        .unwrap()
        .fields
        .iter()
        .map(|f| f.name.clone())
        .collect();
    assert_eq!(names, ["name", "params", "body"]);
    edit(&mut state, "name", "f");
    edit(&mut state, "params", "x, y");
    edit(&mut state, "body", "x^2 + y");
    run(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(print_canonical(&last_expr(&state)), "f(x, y) := x^2 + y");
    // The name is now a function: f(3, 4) parses as a call.
    let call = parse("f(3, 4)", &state.session.parse_context()).expect("parses");
    assert!(
        matches!(&call, Expr::Node(Head::Call(name), _) if name.as_str() == "f"),
        "{call:?}"
    );
}

#[test]
fn the_function_form_refuses_a_bad_name_params_or_body() {
    let mut state = AppState::new();
    run(&mut state, "declare.function");
    edit(&mut state, "name", "pi"); // a reserved constant
    edit(&mut state, "params", "x");
    edit(&mut state, "body", "x");
    run(&mut state, "form.submit");
    assert_eq!(error(&state, "name").as_deref(), Some("a function name"));
    assert!(state.form.is_some(), "the form stays open");

    edit(&mut state, "name", "sin"); // a built-in function
    run(&mut state, "form.submit");
    assert_eq!(error(&state, "name").as_deref(), Some("a function name"));

    edit(&mut state, "name", "f");
    edit(&mut state, "params", "");
    run(&mut state, "form.submit");
    assert_eq!(
        error(&state, "params").as_deref(),
        Some("at least one parameter")
    );

    edit(&mut state, "params", "x, x"); // repeated
    run(&mut state, "form.submit");
    assert_eq!(
        error(&state, "params").as_deref(),
        Some("distinct variable names separated by commas")
    );

    edit(&mut state, "params", "x, pi"); // a constant as a parameter
    run(&mut state, "form.submit");
    assert_eq!(
        error(&state, "params").as_deref(),
        Some("distinct variable names separated by commas")
    );

    edit(&mut state, "params", "x");
    edit(&mut state, "body", "x +");
    run(&mut state, "form.submit");
    assert_eq!(error(&state, "body").as_deref(), Some("an expression"));
    assert!(state.form.is_some(), "the form stays open");
    assert!(state.session.entries().is_empty(), "nothing was appended");
}

// ---------------------------------------------------------------- Vector

#[test]
fn the_vector_form_asks_the_size_then_the_components() {
    let mut state = with_entry("abs(y)");
    run(&mut state, "declare.vector");
    // The name starts as the highlighted entry's preferred variable; Size defaults to 2.
    assert_eq!(text(&state, "name"), "y");
    assert_eq!(text(&state, "size"), "2");
    edit(&mut state, "name", "v");
    edit(&mut state, "size", "3");
    run(&mut state, "form.submit");
    // The components form: one field per component, pre-filled 0, labeled v[1]…
    let form = state.form.as_ref().expect("a form is open");
    assert_eq!(form.command.as_str(), "declare.vector");
    let names: Vec<&str> = form.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["name", "e:0", "e:1", "e:2"]);
    let labels: Vec<&str> = form.fields.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(labels, ["Vector", "v[1]", "v[2]", "v[3]"]);
    assert_eq!(text(&state, "e:1"), "0");
    edit(&mut state, "e:0", "1");
    edit(&mut state, "e:1", "x");
    edit(&mut state, "e:2", "3");
    run(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(print_canonical(&last_expr(&state)), "v := [1, x, 3]");
}

#[test]
fn the_vector_form_refuses_a_bad_name_size_or_cell() {
    let mut state = AppState::new();
    run(&mut state, "declare.vector");
    edit(&mut state, "name", "pi");
    edit(&mut state, "size", "2");
    run(&mut state, "form.submit");
    assert_eq!(error(&state, "name").as_deref(), Some("a variable name"));

    edit(&mut state, "name", "v");
    edit(&mut state, "size", "0");
    run(&mut state, "form.submit");
    assert_eq!(
        error(&state, "size").as_deref(),
        Some("a whole number from 1 to 16")
    );
    assert!(
        state
            .form
            .as_ref()
            .unwrap()
            .fields
            .iter()
            .all(|f| !f.name.starts_with("e:")),
        "still the dimensions form"
    );

    edit(&mut state, "size", "2");
    run(&mut state, "form.submit");
    edit(&mut state, "e:0", "1 +");
    run(&mut state, "form.submit");
    assert_eq!(error(&state, "e:0").as_deref(), Some("an expression"));
    assert!(state.form.is_some(), "the form stays open");
    assert!(state.session.entries().is_empty(), "nothing was appended");
}

// ---------------------------------------------------------------- Matrix

#[test]
fn the_matrix_form_asks_the_dims_then_the_cells() {
    let mut state = AppState::new();
    run(&mut state, "declare.matrix");
    let names: Vec<String> = state
        .form
        .as_ref()
        .unwrap()
        .fields
        .iter()
        .map(|f| f.name.clone())
        .collect();
    assert_eq!(names, ["name", "rows", "cols"]);
    assert_eq!(text(&state, "rows"), "2");
    assert_eq!(text(&state, "cols"), "2");
    edit(&mut state, "name", "A");
    edit(&mut state, "cols", "3");
    run(&mut state, "form.submit");
    let form = state.form.as_ref().expect("a form is open");
    assert_eq!(form.fields.len(), 1 + 2 * 3);
    let labels: Vec<&str> = form.fields.iter().map(|f| f.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Matrix", "A[1,1]", "A[1,2]", "A[1,3]", "A[2,1]", "A[2,2]", "A[2,3]"
        ]
    );
    for (i, value) in ["1", "2", "3", "4", "5", "6"].iter().enumerate() {
        edit(&mut state, &format!("e:{}:{}", i / 3, i % 3), value);
    }
    run(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(
        print_canonical(&last_expr(&state)),
        "A := [[1, 2, 3], [4, 5, 6]]"
    );
}

#[test]
fn the_matrix_form_refuses_a_bad_dim() {
    let mut state = AppState::new();
    run(&mut state, "declare.matrix");
    edit(&mut state, "name", "A");
    edit(&mut state, "rows", "5");
    run(&mut state, "form.submit");
    assert_eq!(
        error(&state, "rows").as_deref(),
        Some("a whole number from 1 to 4")
    );
    assert!(state.form.is_some());
    assert!(state.session.entries().is_empty());
}

#[test]
fn editing_the_components_name_relabels_the_cells() {
    let mut state = AppState::new();
    run(&mut state, "declare.matrix");
    edit(&mut state, "name", "A");
    run(&mut state, "form.submit"); // 2x2 by default
    edit(&mut state, "name", "B");
    let labels: Vec<String> = state
        .form
        .as_ref()
        .unwrap()
        .fields
        .iter()
        .map(|f| f.label.clone())
        .collect();
    assert_eq!(labels, ["Matrix", "B[1,1]", "B[1,2]", "B[2,1]", "B[2,2]"]);
}

#[test]
fn the_matrix_form_refuses_a_relation_as_a_cell() {
    let mut state = AppState::new();
    run(&mut state, "declare.matrix");
    edit(&mut state, "name", "A");
    run(&mut state, "form.submit");
    for (field, value) in [
        ("e:0:0", "x = 1"),
        ("e:0:1", "2"),
        ("e:1:0", "3"),
        ("e:1:1", "4"),
    ] {
        edit(&mut state, field, value);
    }
    run(&mut state, "form.submit");
    assert_eq!(
        error(&state, "e:0:0").as_deref(),
        Some("an expression, not a relation")
    );
    assert!(state.form.is_some(), "the form stays open");
    assert!(state.session.entries().is_empty(), "nothing was appended");
}

#[test]
fn the_matrix_form_refuses_a_condition_as_a_cell() {
    let mut state = AppState::new();
    run(&mut state, "declare.matrix");
    edit(&mut state, "name", "A");
    run(&mut state, "form.submit");
    for (field, value) in [
        ("e:0:0", "x > 0 and y > 0"),
        ("e:0:1", "2"),
        ("e:1:0", "3"),
        ("e:1:1", "4"),
    ] {
        edit(&mut state, field, value);
    }
    run(&mut state, "form.submit");
    assert_eq!(
        error(&state, "e:0:0").as_deref(),
        Some("an expression, not a relation")
    );
    assert!(state.form.is_some(), "the form stays open");
    assert!(state.session.entries().is_empty(), "nothing was appended");
}

#[test]
fn a_vector_of_equal_rows_is_the_matrix_its_text_reads_back_as() {
    let mut state = AppState::new();
    run(&mut state, "declare.vector");
    edit(&mut state, "name", "v");
    edit(&mut state, "size", "2");
    run(&mut state, "form.submit");
    edit(&mut state, "e:0", "[1, 2]");
    edit(&mut state, "e:1", "[3, 4]");
    run(&mut state, "form.submit");
    let got = last_expr(&state);
    let text = print_canonical(&got);
    assert_eq!(text, "v := [[1, 2], [3, 4]]");
    assert_eq!(parse_canonical(&text), Ok(got));
}
