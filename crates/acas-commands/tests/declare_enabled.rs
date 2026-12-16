//! Declare ▸ Variable… takes input only where it counts: Bounds is editable only when the
//! Domain is Integer or Real and the Interval is Range, Value only when the Domain is Value. A
//! disabled field is shown greyed, ignores edits and clicks, keeps its text and is skipped by
//! Tab; the state follows the Domain and Interval choices however they change (a letter, the
//! arrow keys, or another name whose declaration is re-read).

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, update};

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &Registry::builtin(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn index(state: &AppState, name: &str) -> usize {
    let form = state.form.as_ref().expect("a form is open");
    form.fields
        .iter()
        .position(|f| f.name == name)
        .unwrap_or_else(|| panic!("no field {name}"))
}

fn edit(state: &mut AppState, name: &str, text: &str) {
    let i = index(state, name);
    act(state, Action::FormEdit(i, text.to_string()));
}

fn text(state: &AppState, name: &str) -> String {
    let form = state.form.as_ref().expect("a form is open");
    form.fields[index(state, name)].text.clone()
}

fn enabled(state: &AppState, name: &str) -> bool {
    let form = state.form.as_ref().expect("a form is open");
    form.fields[index(state, name)].enabled
}

/// The (bounds, value) enabled flags.
fn flags(state: &AppState) -> (bool, bool) {
    (enabled(state, "bounds"), enabled(state, "value"))
}

fn focused(state: &AppState) -> String {
    let form = state.form.as_ref().expect("a form is open");
    form.fields[form.focus].name.clone()
}

fn focus(state: &mut AppState, name: &str) {
    let i = index(state, name);
    act(state, Action::FormFocus(i));
}

fn open() -> AppState {
    let mut state = AppState::new();
    run(&mut state, "declare.variable");
    state
}

#[test]
fn the_form_opens_with_bounds_and_value_disabled() {
    let state = open();
    assert_eq!(flags(&state), (false, false));
    for name in ["name", "domain", "interval"] {
        assert!(enabled(&state, name), "{name}");
    }
}

#[test]
fn bounds_follow_the_range_interval() {
    let mut state = open();
    edit(&mut state, "interval", "r");
    assert_eq!(flags(&state), (true, false));
    edit(&mut state, "interval", "p");
    assert_eq!(flags(&state), (false, false));
    edit(&mut state, "interval", "r");
    edit(&mut state, "domain", "i");
    assert_eq!(flags(&state), (true, false));
}

#[test]
fn value_follows_the_value_domain() {
    let mut state = open();
    edit(&mut state, "domain", "v");
    assert_eq!(flags(&state), (false, true));
    edit(&mut state, "domain", "r");
    assert_eq!(flags(&state), (false, false));
}

#[test]
fn bounds_are_off_for_the_value_and_complex_domains_even_with_a_range() {
    let mut state = open();
    edit(&mut state, "interval", "r");
    edit(&mut state, "domain", "v");
    assert_eq!(flags(&state), (false, true));
    edit(&mut state, "domain", "c");
    assert_eq!(flags(&state), (false, false));
    edit(&mut state, "domain", "r");
    assert_eq!(flags(&state), (true, false));
}

#[test]
fn the_arrow_keys_update_the_state_too() {
    let mut state = open();
    // Interval: All → Positive → … → Range is five steps forward.
    let interval = index(&state, "interval");
    for _ in 0..5 {
        act(&mut state, Action::FormStep(interval, 1));
    }
    assert_eq!(text(&state, "interval"), "Range");
    assert_eq!(flags(&state), (true, false));
    act(&mut state, Action::FormStep(interval, 1));
    assert_eq!(text(&state, "interval"), "All");
    assert_eq!(flags(&state), (false, false));
    // Domain: Real → Complex → Value (wrapping) is two steps forward.
    let domain = index(&state, "domain");
    act(&mut state, Action::FormStep(domain, 1));
    act(&mut state, Action::FormStep(domain, 1));
    assert_eq!(text(&state, "domain"), "Value");
    assert_eq!(flags(&state), (false, true));
}

#[test]
fn a_disabled_field_ignores_edits_and_keeps_its_text() {
    let mut state = open();
    edit(&mut state, "bounds", "(5, 9)");
    edit(&mut state, "value", "42");
    assert_eq!(text(&state, "bounds"), "(0, inf)");
    assert_eq!(text(&state, "value"), "");
    edit(&mut state, "domain", "v");
    edit(&mut state, "value", "42");
    assert_eq!(text(&state, "value"), "42");
    // Switching away keeps what was typed, and typing is refused again.
    edit(&mut state, "domain", "r");
    assert_eq!(text(&state, "value"), "42");
    edit(&mut state, "value", "7");
    assert_eq!(text(&state, "value"), "42");
}

#[test]
fn picking_an_option_never_leaves_the_focus_on_a_disabled_field() {
    let mut state = open();
    // A picked option moves the focus on; the next field is Bounds, which Positive disables.
    focus(&mut state, "interval");
    edit(&mut state, "interval", "p");
    assert!(enabled(&state, &focused(&state)), "{}", focused(&state));
    // Range enables Bounds first, and the focus lands on it.
    focus(&mut state, "interval");
    edit(&mut state, "interval", "r");
    assert_eq!(focused(&state), "bounds");
    // The Value domain moves on to the Interval, which stays enabled.
    focus(&mut state, "domain");
    edit(&mut state, "domain", "v");
    assert!(enabled(&state, &focused(&state)), "{}", focused(&state));
}

#[test]
fn a_click_on_a_disabled_field_does_not_focus_it() {
    let mut state = open();
    let bounds = index(&state, "bounds");
    act(&mut state, Action::FormFocus(bounds));
    assert_ne!(focused(&state), "bounds");
    edit(&mut state, "interval", "r");
    act(&mut state, Action::FormFocus(bounds));
    assert_eq!(focused(&state), "bounds");
}

#[test]
fn tab_skips_the_disabled_fields() {
    let mut state = open();
    // name, domain, interval, bounds (off), value (off): Tab from the interval wraps to the name.
    focus(&mut state, "interval");
    run(&mut state, "form.next");
    assert_eq!(focused(&state), "name");
    run(&mut state, "form.prev");
    assert_eq!(focused(&state), "interval");
    // With Range the bounds are in the ring; with the Value domain the value is.
    focus(&mut state, "interval");
    edit(&mut state, "interval", "r");
    assert_eq!(focused(&state), "bounds");
    run(&mut state, "form.next");
    assert_eq!(focused(&state), "name");
    edit(&mut state, "interval", "a");
    edit(&mut state, "domain", "v");
    focus(&mut state, "interval");
    run(&mut state, "form.next");
    assert_eq!(focused(&state), "value");
    run(&mut state, "form.next");
    assert_eq!(focused(&state), "name");
}

#[test]
fn renaming_to_a_ranged_name_enables_its_bounds() {
    let mut state = open();
    edit(&mut state, "name", "b");
    edit(&mut state, "interval", "r");
    edit(&mut state, "bounds", "(1, inf)");
    run(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Home);
    run(&mut state, "declare.variable");
    edit(&mut state, "name", "b");
    assert_eq!(text(&state, "interval"), "Range");
    assert_eq!(flags(&state), (true, false));
    edit(&mut state, "name", "y");
    assert_eq!(text(&state, "interval"), "All");
    assert_eq!(flags(&state), (false, false));
}

#[test]
fn a_form_opened_on_a_ranged_name_starts_with_its_bounds_enabled() {
    let mut state = open();
    edit(&mut state, "name", "b");
    edit(&mut state, "interval", "r");
    edit(&mut state, "bounds", "[2, 9)");
    run(&mut state, "form.submit");
    let expr = state
        .session
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("the declaration");
    assert!(expr.declaration().is_some());
    // The highlighted entry is the declaration, so the form starts on its variable.
    run(&mut state, "declare.variable");
    assert_eq!(text(&state, "name"), "b");
    assert_eq!(text(&state, "bounds"), "[2, 9)");
    assert_eq!(flags(&state), (true, false));
}

#[test]
fn the_value_domain_declares_through_the_form() {
    let mut state = open();
    edit(&mut state, "name", "m");
    edit(&mut state, "domain", "v");
    edit(&mut state, "value", "5");
    run(&mut state, "form.submit");
    assert_eq!(state.mode, Mode::Home);
    let entry = state
        .session
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("the definition");
    assert_eq!(acas_expr::print_canonical(&entry), "m := 5");
}
