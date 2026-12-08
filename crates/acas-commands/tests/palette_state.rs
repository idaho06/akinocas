//! The command palette's state (implementation-plan P6.5 loop b; ADR 0027 §9, §12, §16;
//! interaction.md §2): `palette.open` (`Ctrl+P`) enters Palette mode with an empty query, the
//! app's text field sends `Action::PaletteEdit`, `↑`/`↓` move the chosen row, `Enter` runs it —
//! the palette closes first, so a math command's form returns where the palette was opened —
//! and `Esc` closes it. A greyed command is refused and the palette stays open (P).

use acas_commands::{Action, AppState, CommandId, Effect, Mode, PaletteState, Registry, update};
use acas_expr::Path;
use acas_expr::parser::parse;
use acas_session::Provenance;

fn registry() -> Registry {
    Registry::builtin()
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::Run(CommandId::new(id)))
}

fn type_query(state: &mut AppState, query: &str) -> Vec<Effect> {
    update(state, &registry(), Action::PaletteEdit(query.to_string()))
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

fn chosen(state: &AppState) -> String {
    let palette = state.palette.as_ref().expect("open");
    registry().palette_matches(&palette.query, Mode::Home)[palette.selected]
        .id
        .as_str()
        .to_string()
}

// ---------------------------------------------------------------- open and close

#[test]
fn palette_open_enters_palette_mode_with_an_empty_query() {
    let mut state = with_entry("x");
    assert!(run(&mut state, "palette.open").is_empty());
    assert_eq!(state.mode, Mode::Palette);
    assert_eq!(state.return_mode, Mode::Home);
    assert_eq!(
        state.palette,
        Some(PaletteState {
            query: String::new(),
            selected: 0
        })
    );
}

#[test]
fn the_palette_is_available_now() {
    assert!(registry().is_available("palette.open"));
}

#[test]
fn palette_close_goes_back_and_forgets_the_query() {
    let mut state = with_entry("x");
    run(&mut state, "palette.open");
    type_query(&mut state, "fac");
    run(&mut state, "palette.close");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.palette, None);
}

#[test]
fn a_palette_opened_from_select_returns_to_select_with_the_selection() {
    // ADR 0027 §9.
    let mut state = with_entry("a+b");
    run(&mut state, "select.start");
    run(&mut state, "palette.open");
    run(&mut state, "palette.close");
    assert_eq!(state.mode, Mode::Select);
    assert_eq!(state.selection, Some(Path::root().child(0)));
}

// ---------------------------------------------------------------- query and rows

#[test]
fn typing_sets_the_query_and_chooses_the_first_row() {
    let mut state = with_entry("x");
    run(&mut state, "palette.open");
    run(&mut state, "palette.next");
    type_query(&mut state, "int");
    let palette = state.palette.as_ref().expect("open");
    assert_eq!(palette.query, "int");
    assert_eq!(palette.selected, 0);
    assert_eq!(chosen(&state), "calculus.integrate");
}

#[test]
fn up_and_down_move_the_chosen_row_within_the_matches() {
    let mut state = with_entry("x");
    run(&mut state, "palette.open");
    type_query(&mut state, "in");
    let rows = registry().palette_matches("in", Mode::Home).len();
    run(&mut state, "palette.prev");
    assert_eq!(
        state.palette.as_ref().unwrap().selected,
        0,
        "stops at the top"
    );
    run(&mut state, "palette.next");
    assert_eq!(state.palette.as_ref().unwrap().selected, 1);
    for _ in 0..rows + 3 {
        run(&mut state, "palette.next");
    }
    assert_eq!(
        state.palette.as_ref().unwrap().selected,
        rows - 1,
        "stops at the bottom"
    );
}

// ---------------------------------------------------------------- running a row

#[test]
fn enter_on_a_math_command_opens_its_form_and_esc_returns_where_the_palette_was_opened() {
    let mut state = with_entry("a+b");
    run(&mut state, "select.start");
    run(&mut state, "palette.open");
    type_query(&mut state, "fact");
    run(&mut state, "palette.run");
    assert_eq!(state.palette, None);
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        state.form.as_ref().map(|f| f.command.as_str()),
        Some("algebra.factor")
    );
    run(&mut state, "form.cancel");
    assert_eq!(state.mode, Mode::Select);
}

#[test]
fn enter_on_an_app_command_runs_it_at_once() {
    let mut state = with_entry("x");
    run(&mut state, "palette.open");
    type_query(&mut state, "about");
    run(&mut state, "palette.run");
    assert_eq!(state.palette, None);
    assert_eq!(state.mode, Mode::Home);
    assert!(state.status_text(&registry()).starts_with("AkinoCAS "));
}

#[test]
fn enter_on_a_greyed_command_is_refused_and_the_palette_stays_open() {
    // Check greyed as a later phase's command would be (ADR 0027 §4).
    let registry = registry().with_unavailable(&["algebra.check"]);
    let mut state = with_entry("x = 1");
    let act = |state: &mut AppState, action| update(state, &registry, action);
    act(&mut state, Action::Run(CommandId::new("palette.open")));
    act(&mut state, Action::PaletteEdit("check".to_string()));
    assert_eq!(chosen(&state), "algebra.check");
    assert!(act(&mut state, Action::Run(CommandId::new("palette.run"))).is_empty());
    assert_eq!(state.mode, Mode::Palette);
    assert!(state.palette.is_some());
    assert_eq!(state.status_text(&registry), "Check: not available yet");
}

#[test]
fn enter_with_no_match_does_nothing() {
    let mut state = with_entry("x");
    run(&mut state, "palette.open");
    type_query(&mut state, "qqq");
    assert!(run(&mut state, "palette.run").is_empty());
    assert_eq!(state.mode, Mode::Palette);
}
