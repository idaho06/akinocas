//! What the menu items' new App commands do (implementation-plan P6.4 loop b; ADR 0027 §4;
//! interaction.md §4): the Session submenus set a setting (with undo) and the `session.*`
//! commands cycle it; zoom changes the math size; Quit, About, Copy as text / LaTeX, and
//! Insert entry from Home.

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, Setting, update};
use acas_expr::parser::{ImplicitMul, InputMode, parse};
use acas_expr::{print_canonical, print_latex};
use acas_session::{AngleUnit, Domain, Provenance};

fn registry() -> Registry {
    Registry::builtin()
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::Run(CommandId::new(id)))
}

fn set(state: &mut AppState, setting: Setting) -> Vec<Effect> {
    update(state, &registry(), Action::SetSetting(setting))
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

fn status(state: &AppState) -> String {
    state.status_text(&registry())
}

// ---------------------------------------------------------------- every item works

/// The available menu commands, none of which may answer "not available yet".
#[test]
fn no_available_command_is_not_available_yet() {
    let registry = registry();
    for spec in registry.iter().filter(|s| s.available) {
        let id = spec.id.as_str();
        let mut state = with_entry("a+b");
        run(&mut state, id);
        assert!(
            !status(&state).ends_with("not available yet"),
            "{id}: {}",
            status(&state)
        );
    }
}

// ---------------------------------------------------------------- the Session settings

#[test]
fn a_submenu_value_sets_the_setting() {
    let mut state = AppState::new();
    assert!(set(&mut state, Setting::Angles(AngleUnit::Degree)).is_empty());
    assert_eq!(state.session.settings().angle_unit, AngleUnit::Degree);
    set(&mut state, Setting::Domain(Domain::Complex));
    assert_eq!(state.session.settings().domain, Domain::Complex);
    set(&mut state, Setting::InputMode(InputMode::Word));
    assert_eq!(state.session.settings().input_mode, InputMode::Word);
    set(&mut state, Setting::Multiplication(ImplicitMul::Tight));
    assert_eq!(state.session.settings().implicit_mul, ImplicitMul::Tight);
}

#[test]
fn setting_a_value_can_be_undone() {
    let mut state = AppState::new();
    set(&mut state, Setting::Angles(AngleUnit::Degree));
    run(&mut state, "edit.undo");
    assert_eq!(state.session.settings().angle_unit, AngleUnit::Radian);
    run(&mut state, "edit.redo");
    assert_eq!(state.session.settings().angle_unit, AngleUnit::Degree);
}

#[test]
fn setting_the_current_value_changes_nothing_and_adds_no_undo_step() {
    let mut state = AppState::new();
    set(&mut state, Setting::Angles(AngleUnit::Radian));
    run(&mut state, "edit.undo");
    assert_eq!(status(&state), "Nothing to undo");
}

#[test]
fn the_session_commands_cycle_their_setting() {
    let mut state = AppState::new();
    run(&mut state, "session.angles");
    assert_eq!(state.session.settings().angle_unit, AngleUnit::Degree);
    run(&mut state, "session.angles");
    assert_eq!(state.session.settings().angle_unit, AngleUnit::Radian);
    run(&mut state, "session.domain");
    assert_eq!(state.session.settings().domain, Domain::Complex);
    run(&mut state, "session.input_mode");
    assert_eq!(state.session.settings().input_mode, InputMode::Word);
    run(&mut state, "session.multiplication");
    assert_eq!(state.session.settings().implicit_mul, ImplicitMul::Tight);
}

#[test]
fn a_cycle_is_one_undo_step() {
    let mut state = AppState::new();
    run(&mut state, "session.domain");
    run(&mut state, "edit.undo");
    assert_eq!(state.session.settings().domain, Domain::Real);
}

#[test]
fn a_setting_shows_on_the_status_line() {
    let mut state = AppState::new();
    run(&mut state, "session.angles");
    assert!(state.status_line(&registry()).settings.ends_with("deg"));
}

// ---------------------------------------------------------------- zoom

#[test]
fn zoom_steps_the_math_size_within_limits() {
    // P: from −4 to +8 steps; the app maps a step to the math size.
    let mut state = AppState::new();
    assert_eq!(state.zoom, 0);
    run(&mut state, "view.zoom_in");
    assert_eq!(state.zoom, 1);
    run(&mut state, "view.zoom_out");
    run(&mut state, "view.zoom_out");
    assert_eq!(state.zoom, -1);
    for _ in 0..20 {
        run(&mut state, "view.zoom_out");
    }
    assert_eq!(state.zoom, -4);
    for _ in 0..20 {
        run(&mut state, "view.zoom_in");
    }
    assert_eq!(state.zoom, 8);
}

#[test]
fn zoom_is_not_an_undo_step() {
    let mut state = AppState::new();
    run(&mut state, "view.zoom_in");
    run(&mut state, "edit.undo");
    assert_eq!(state.zoom, 1);
    assert_eq!(status(&state), "Nothing to undo");
}

// ---------------------------------------------------------------- quit and about

#[test]
fn quit_asks_the_app_to_close() {
    let mut state = AppState::new();
    assert_eq!(run(&mut state, "app.quit"), [Effect::Quit]);
}

#[test]
fn about_names_the_app_its_version_and_licence() {
    let mut state = AppState::new();
    run(&mut state, "help.about");
    let text = status(&state);
    assert!(text.starts_with("AkinoCAS "), "{text}");
    assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
    assert!(text.contains("GPL"), "{text}");
}

// ---------------------------------------------------------------- copy

#[test]
fn copy_as_text_copies_the_canonical_text() {
    let mut state = with_entry("a+b^2");
    let expected = print_canonical(&parse("a+b^2", &state.session.parse_context()).unwrap());
    assert_eq!(
        run(&mut state, "entry.copy_text"),
        [Effect::CopyText(expected)]
    );
}

#[test]
fn copy_as_latex_copies_the_latex() {
    let mut state = with_entry("a+b^2");
    let expected = print_latex(&parse("a+b^2", &state.session.parse_context()).unwrap());
    assert_eq!(
        run(&mut state, "entry.copy_latex"),
        [Effect::CopyText(expected)]
    );
}

#[test]
fn copy_in_select_copies_the_part() {
    let mut state = with_entry("a+b^2");
    run(&mut state, "select.start");
    run(&mut state, "select.next");
    let part = print_canonical(&parse("b^2", &state.session.parse_context()).unwrap());
    assert_eq!(run(&mut state, "entry.copy_text"), [Effect::CopyText(part)]);
    assert_eq!(state.mode, Mode::Select, "copying keeps the selection");
}

#[test]
fn copy_with_nothing_highlighted_is_refused() {
    let mut state = AppState::new();
    assert!(run(&mut state, "entry.copy_text").is_empty());
    assert_eq!(status(&state), "Copy as text: no entry highlighted");
}

// ---------------------------------------------------------------- insert entry from Home

#[test]
fn insert_entry_from_home_starts_the_author_line_with_it() {
    // Edit ▸ Insert entry into author line, from the menu (opened in Home).
    let mut state = with_entry("a+b");
    let text = print_canonical(&parse("a+b", &state.session.parse_context()).unwrap());
    let effects = run(&mut state, "author.insert_entry");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(effects, [Effect::InsertText(text)]);
}
