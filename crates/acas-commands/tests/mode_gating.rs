//! Commands are gated by mode in `update()`: a command
//! runs only in the modes it is registered for, except that a Home command run in Select leaves
//! Select first. The palette lists, and the
//! menus enable, only what can run in the mode they return to.

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, update};
use acas_expr::parser::parse;
use acas_session::Provenance;

/// A state with `texts` authored as #1, #2, …, the last one highlighted.
fn with_entries(texts: &[&str]) -> AppState {
    let mut state = AppState::new();
    for text in texts {
        let expr = parse(text, &state.session.parse_context()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

fn message(state: &AppState) -> String {
    state
        .message
        .as_ref()
        .map(|m| m.text.clone())
        .unwrap_or_default()
}

fn spec_runs_in(id: &str, mode: Mode) -> bool {
    Registry::builtin()
        .get(id)
        .unwrap_or_else(|| panic!("{id} is registered"))
        .runs_in(mode)
}

// ---------------------------------------------------------------- runs_in

#[test]
fn a_command_runs_in_its_registered_modes() {
    assert!(spec_runs_in("algebra.simplify", Mode::Home));
    assert!(spec_runs_in("algebra.simplify", Mode::Select));
    assert!(!spec_runs_in("algebra.simplify", Mode::Plot));
    assert!(spec_runs_in("plot.cross_left", Mode::Plot));
    assert!(!spec_runs_in("plot.cross_left", Mode::Home));
    assert!(!spec_runs_in("select.parent", Mode::Home));
    assert!(spec_runs_in("form.submit", Mode::Form));
    assert!(!spec_runs_in("form.submit", Mode::Home));
}

#[test]
fn a_home_command_runs_in_select_too() {
    assert!(spec_runs_in("author.start", Mode::Select));
    assert!(spec_runs_in("entry.delete", Mode::Select));
    assert!(!spec_runs_in("author.start", Mode::Plot));
}

// ---------------------------------------------------------------- the audit

#[test]
fn file_view_and_copy_commands_also_run_in_plot() {
    for id in [
        "session.new",
        "session.open",
        "session.open_recent",
        "session.save",
        "session.save_as",
        "export.latex",
        "export.plot",
        "app.preferences",
        "app.reset_preferences",
        "app.quit",
        "view.plot_pane",
        "view.plot_pane_location",
        "view.zoom_in",
        "view.zoom_out",
        "view.theme",
        "session.copy_text",
        "plot.copy_image",
        "plot.options",
        "plot.clear",
        "edit.undo",
        "edit.redo",
        "palette.open",
    ] {
        assert!(spec_runs_in(id, Mode::Plot), "{id} runs in Plot");
        assert!(spec_runs_in(id, Mode::Home), "{id} runs in Home");
    }
}

#[test]
fn math_author_entry_and_select_commands_do_not_run_in_plot() {
    for id in [
        "algebra.simplify",
        "calculus.integrate",
        "author.start",
        "entry.delete",
        "entry.reevaluate",
        "entry.copy",
        "entry.copy_latex",
        "entry.copy_text",
        "nav.next",
        "select.start",
        "session.input_mode",
        "session.precision",
        "session.radix",
    ] {
        assert!(!spec_runs_in(id, Mode::Plot), "{id} does not run in Plot");
    }
}

#[test]
fn every_menu_item_runs_in_home_and_select() {
    // The menu bar opens from Home and Select, and runs its item in the mode it returns to.
    let registry = Registry::builtin();
    for menu in registry.menus() {
        for item in menu.items {
            // A pure submenu parent — Help ▸ Demos — has no command to run.
            if item.command.as_str().is_empty() {
                continue;
            }
            let spec = registry.get(item.command.as_str()).expect("registered");
            assert!(
                spec.runs_in(Mode::Home),
                "{} runs in Home",
                spec.id.as_str()
            );
            assert!(
                spec.runs_in(Mode::Select),
                "{} runs in Select",
                spec.id.as_str()
            );
        }
    }
}

#[test]
fn insert_entry_runs_in_home_select_author_and_form() {
    // Edit ▸ Insert entry starts the author line from Home or Select, so its F3/F4 keys
    // now work there too; in Select it inserts the selected part.
    for mode in [Mode::Home, Mode::Select, Mode::Author, Mode::Form] {
        assert!(spec_runs_in("author.insert_entry", mode), "{mode:?}");
        assert!(spec_runs_in("author.insert_entry_paren", mode), "{mode:?}");
    }
    assert!(!spec_runs_in("author.insert_entry", Mode::Plot));
}

// ---------------------------------------------------------------- update()

#[test]
fn a_command_not_registered_for_the_mode_is_refused() {
    let mut state = with_entries(&["x^2"]);
    state.mode = Mode::Plot;
    let effects = run(&mut state, "author.start");
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Plot);
    assert_eq!(message(&state), "Author: not in PLOT mode");
}

#[test]
fn a_select_only_command_is_refused_in_home() {
    let mut state = with_entries(&["x^2"]);
    run(&mut state, "select.parent");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
    assert!(
        message(&state).ends_with("not in HOME mode"),
        "{}",
        message(&state)
    );
}

#[test]
fn a_home_command_in_select_leaves_select_then_runs() {
    let mut state = with_entries(&["x^2 + y"]);
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    run(&mut state, "nav.next");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
}

#[test]
fn author_start_in_select_keeps_the_selection() {
    // `A` in Select enters Author mode with the part still selected, so F3/F4 paste the
    // selected part into the author line.
    let mut state = with_entries(&["x^2 + y"]);
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    let selection = state.selection.clone();
    assert!(selection.is_some());
    let effects = run(&mut state, "author.start");
    assert!(effects.is_empty());
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.selection, selection);
}

#[test]
fn a_command_registered_for_select_keeps_the_selection() {
    let mut state = with_entries(&["x^2 + y"]);
    run(&mut state, "select.start");
    let selection = state.selection.clone();
    run(&mut state, "entry.copy_text");
    assert_eq!(state.selection, selection);
}

#[test]
fn file_and_view_commands_run_in_plot() {
    let mut state = with_entries(&["x^2"]);
    state.mode = Mode::Plot;
    let zoom = state.zoom;
    run(&mut state, "view.zoom_in");
    assert_ne!(state.zoom, zoom);
    assert_eq!(state.mode, Mode::Plot);
    let effects = run(&mut state, "session.save");
    assert!(!effects.is_empty(), "{}", message(&state));
}

// ---------------------------------------------------------------- palette and menus

fn palette_ids(mode: Mode) -> Vec<String> {
    Registry::builtin()
        .palette_matches("", mode)
        .iter()
        .map(|spec| spec.id.as_str().to_string())
        .collect()
}

#[test]
fn the_palette_from_plot_lists_only_what_runs_in_plot() {
    let ids = palette_ids(Mode::Plot);
    for id in [
        "export.plot",
        "session.save",
        "plot.options",
        "view.zoom_in",
    ] {
        assert!(ids.contains(&id.to_string()), "{id} in {ids:?}");
    }
    for id in ["algebra.simplify", "author.start", "entry.delete"] {
        assert!(!ids.contains(&id.to_string()), "{id} not in {ids:?}");
    }
}

#[test]
fn the_palette_from_home_or_select_is_unchanged() {
    assert_eq!(palette_ids(Mode::Home), palette_ids(Mode::Select));
    let ids = palette_ids(Mode::Home);
    assert!(ids.contains(&"algebra.simplify".to_string()));
    assert!(ids.contains(&"author.start".to_string()));
}

#[test]
fn a_menu_enables_an_item_by_availability_and_mode() {
    let registry = Registry::builtin();
    assert!(registry.is_enabled("algebra.simplify", Mode::Home));
    assert!(!registry.is_enabled("algebra.simplify", Mode::Plot));
    assert!(registry.is_enabled("session.save", Mode::Plot));
    // A greyed command stays greyed in every mode.
    let greyed = Registry::builtin().with_unavailable(&["algebra.check"]);
    assert!(!greyed.is_enabled("algebra.check", Mode::Home));
}

#[test]
fn f10_s_menu_open_is_refused_in_plot_but_a_click_opens_the_menu() {
    let mut state = with_entries(&["x^2"]);
    state.mode = Mode::Plot;
    run(&mut state, "menu.open");
    assert_eq!(state.mode, Mode::Plot);
    update(&mut state, &Registry::builtin(), Action::OpenMenu);
    assert_eq!(state.mode, Mode::Menu);
    assert_eq!(state.return_mode, Mode::Plot);
    run(&mut state, "menu.close");
    assert_eq!(state.mode, Mode::Plot);
}

#[test]
fn a_click_opens_the_menu_from_home_and_keeps_the_selection_in_select() {
    let mut state = with_entries(&["x^2 + y"]);
    update(&mut state, &Registry::builtin(), Action::OpenMenu);
    assert_eq!(state.mode, Mode::Menu);
    run(&mut state, "menu.close");
    run(&mut state, "select.start");
    let selection = state.selection.clone();
    update(&mut state, &Registry::builtin(), Action::OpenMenu);
    assert_eq!(state.return_mode, Mode::Select);
    assert_eq!(state.selection, selection);
}
