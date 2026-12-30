//! The status line's mode and settings words in Spanish.

use acas_commands::{AppState, Lang, Registry};
use acas_session::{AngleUnit, Domain, Precision};

fn line(state: &AppState) -> (String, String) {
    let line = state.status_line(&Registry::builtin());
    (line.mode, line.settings)
}

fn pair(mode: &str, settings: &str) -> (String, String) {
    (mode.to_owned(), settings.to_owned())
}

#[test]
fn the_mode_and_the_settings_follow_the_states_language() {
    let mut state = AppState::new();
    assert_eq!(line(&state), pair("HOME", "char · normal · real · rad"));
    state.system_lang = Lang::Es;
    assert_eq!(line(&state), pair("INICIO", "car · normal · real · rad"));
}

#[test]
fn every_settings_word_is_translated() {
    let mut state = AppState::new();
    state.system_lang = Lang::Es;
    let mut settings = state.session.settings().clone();
    settings.domain = Domain::Complex;
    settings.angle_unit = AngleUnit::Degree;
    settings.precision = Precision::Approximate;
    settings.digits = Some(6);
    settings.radix_in = 16;
    settings.radix_out = 16;
    state.session.set_settings(settings);
    assert_eq!(
        line(&state).1,
        "car · normal · compl · grad · aprox 6 · base 16"
    );
}
