//! View ▸ Theme (implementation-plan P9.2a; ADR 0031 §6): `view.theme` cycles the theme
//! preference System → Light → Dark → System, says the new one on the status line and asks the
//! app to save and apply the preferences. It is not an undo step and does not touch the
//! session (ADR 0019 §4).

use acas_commands::{Action, AppState, CommandId, Effect, Mode, Registry, Theme, update};

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

#[test]
fn theme_is_available() {
    assert!(Registry::builtin().is_available("view.theme"));
}

#[test]
fn view_theme_cycles_and_asks_to_save() {
    let mut state = AppState::new();
    for (theme, name) in [
        (Theme::Light, "Light"),
        (Theme::Dark, "Dark"),
        (Theme::System, "System"),
    ] {
        let effects = run(&mut state, "view.theme");
        assert_eq!(state.prefs.theme, theme);
        assert_eq!(effects, vec![Effect::SavePreferences(state.prefs.clone())]);
        assert_eq!(
            state.status_text(&Registry::builtin()),
            format!("Theme: {name}")
        );
    }
}

#[test]
fn the_theme_is_not_an_undo_step_and_keeps_the_session_clean() {
    let mut state = AppState::new();
    let revision = state.session.revision();
    run(&mut state, "view.theme");
    assert_eq!(state.session.revision(), revision);
    assert!(!state.dirty());
}

#[test]
fn the_theme_changes_from_the_plot_pane_too() {
    let mut state = AppState::new();
    state.mode = Mode::Plot;
    run(&mut state, "view.theme");
    assert_eq!(state.prefs.theme, Theme::Light);
    assert_eq!(state.mode, Mode::Plot);
}
