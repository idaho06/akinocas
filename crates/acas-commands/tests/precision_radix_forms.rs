//! Session ▸ Precision… and Session ▸ Radix…: two forms that set the session's precision mode
//! and digits, and its input and output base. A submit is one undo step; a bad number keeps
//! the form open. The status line shows a non-default precision or base.

use acas_commands::{
    Action, AppState, ArgKind, CommandId, Effect, FieldKind, Mode, Registry, update,
};
use acas_session::{Precision, SessionSettings};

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

fn texts(state: &AppState) -> Vec<(String, String, String)> {
    let form = state.form.as_ref().expect("a form is open");
    form.fields
        .iter()
        .map(|f| (f.name.clone(), f.label.clone(), f.text.clone()))
        .collect()
}

fn options(state: &AppState, name: &str) -> Vec<(String, char)> {
    let form = state.form.as_ref().expect("a form is open");
    let field = &form.fields[field_index(state, name)];
    match &field.kind {
        FieldKind::Arg(ArgKind::Choice { options, .. }) => options
            .iter()
            .map(|o| (o.label.clone(), o.letter))
            .collect(),
        other => panic!("{name} is not a choice: {other:?}"),
    }
}

fn s(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.to_string(), b.to_string(), c.to_string())
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

fn settings_line(state: &AppState) -> String {
    state.status_line(&Registry::builtin()).settings
}

// ---------------------------------------------------------------- precision

#[test]
fn both_commands_are_available_and_in_the_session_menu() {
    let registry = Registry::builtin();
    for id in ["session.precision", "session.radix"] {
        assert!(registry.is_available(id), "{id}");
    }
    let menus = registry.menus();
    let session = menus
        .iter()
        .find(|menu| menu.title == "Session")
        .expect("a Session menu");
    let labels: Vec<&str> = session.items.iter().map(|i| i.label.as_str()).collect();
    assert!(labels.contains(&"Precision…"), "{labels:?}");
    assert!(labels.contains(&"Radix…"), "{labels:?}");
    // Their mnemonics differ from every other item's in the menu.
    let mut letters: Vec<char> = session.items.iter().map(|i| i.mnemonic).collect();
    letters.sort_unstable();
    letters.dedup();
    assert_eq!(letters.len(), session.items.len(), "{labels:?}");
}

#[test]
fn the_precision_form_shows_the_current_values() {
    let mut state = AppState::new();
    assert!(run(&mut state, "session.precision").is_empty());
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        state.form.as_ref().unwrap().command.as_str(),
        "session.precision"
    );
    assert_eq!(
        texts(&state),
        [
            s("precision", "Precision", "Exact"),
            s("digits", "Digits (blank = default)", ""),
        ]
    );
    state.session.set_settings(SessionSettings {
        precision: Precision::Mixed,
        digits: Some(12),
        ..SessionSettings::default()
    });
    run(&mut state, "form.cancel");
    run(&mut state, "session.precision");
    assert_eq!(
        texts(&state),
        [
            s("precision", "Precision", "Mixed"),
            s("digits", "Digits (blank = default)", "12"),
        ]
    );
}

#[test]
fn the_precision_choices_have_their_letters() {
    let mut state = AppState::new();
    run(&mut state, "session.precision");
    assert_eq!(
        options(&state, "precision"),
        [
            ("Exact".to_string(), 'e'),
            ("Mixed".to_string(), 'm'),
            ("Approximate".to_string(), 'a'),
        ]
    );
}

#[test]
fn submitting_sets_the_precision_and_the_digits_in_one_undo_step() {
    let mut state = AppState::new();
    run(&mut state, "session.precision");
    edit(&mut state, "precision", "a");
    edit(&mut state, "digits", "20");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.session.settings().precision, Precision::Approximate);
    assert_eq!(state.session.settings().digits, Some(20));
    assert_eq!(state.form, None);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(status(&state), "Precision: Approximate, 20 digits");
    assert!(state.session.undo());
    assert_eq!(state.session.settings(), &SessionSettings::default());
    assert!(!state.session.undo(), "one step");
}

#[test]
fn a_blank_digits_field_is_the_default() {
    let mut state = AppState::new();
    state.session.set_settings(SessionSettings {
        digits: Some(12),
        ..SessionSettings::default()
    });
    run(&mut state, "session.precision");
    edit(&mut state, "precision", "m");
    edit(&mut state, "digits", "");
    run(&mut state, "form.submit");
    assert_eq!(state.session.settings().precision, Precision::Mixed);
    assert_eq!(state.session.settings().digits, None);
    assert_eq!(status(&state), "Precision: Mixed, default digits");
}

#[test]
fn submitting_unchanged_records_no_undo_step() {
    let mut state = AppState::new();
    run(&mut state, "session.precision");
    run(&mut state, "form.submit");
    assert_eq!(state.session.settings(), &SessionSettings::default());
    assert!(!state.session.undo());
}

#[test]
fn a_bad_digits_value_keeps_the_form_open_with_an_error() {
    for text in ["0", "101", "six", "1.5", "-3"] {
        let mut state = AppState::new();
        run(&mut state, "session.precision");
        edit(&mut state, "precision", "m");
        edit(&mut state, "digits", text);
        assert!(run(&mut state, "form.submit").is_empty(), "{text}");
        let form = state.form.as_ref().expect("still open");
        let field = &form.fields[field_index(&state, "digits")];
        assert_eq!(
            field.error.as_deref(),
            Some("a whole number from 1 to 100"),
            "{text}"
        );
        assert_eq!(
            state.session.settings(),
            &SessionSettings::default(),
            "{text}"
        );
    }
}

#[test]
fn escape_leaves_the_session_alone() {
    let mut state = AppState::new();
    run(&mut state, "session.precision");
    edit(&mut state, "precision", "a");
    assert!(run(&mut state, "form.cancel").is_empty());
    assert_eq!(state.session.settings(), &SessionSettings::default());
    assert_eq!(state.form, None);
}

// ---------------------------------------------------------------- radix

#[test]
fn the_radix_form_shows_the_current_bases() {
    let mut state = AppState::new();
    run(&mut state, "session.radix");
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(
        texts(&state),
        [
            s("radix_in", "Input base", "10"),
            s("radix_out", "Output base", "10"),
        ]
    );
    state.session.set_settings(SessionSettings {
        radix_in: 16,
        radix_out: 2,
        ..SessionSettings::default()
    });
    run(&mut state, "form.cancel");
    run(&mut state, "session.radix");
    assert_eq!(
        texts(&state),
        [
            s("radix_in", "Input base", "16"),
            s("radix_out", "Output base", "2"),
        ]
    );
}

#[test]
fn submitting_sets_the_bases_in_one_undo_step() {
    let mut state = AppState::new();
    run(&mut state, "session.radix");
    edit(&mut state, "radix_out", "2");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.session.settings().radix_in, 10);
    assert_eq!(state.session.settings().radix_out, 2);
    assert_eq!(status(&state), "Radix: in 10, out 2");
    assert!(state.session.undo());
    assert_eq!(state.session.settings().radix_out, 10);
    assert!(!state.session.undo(), "one step");
}

#[test]
fn a_base_outside_two_to_thirty_six_keeps_the_form_open() {
    for (name, text) in [
        ("radix_in", "1"),
        ("radix_in", "37"),
        ("radix_out", "0"),
        ("radix_out", "ten"),
        ("radix_out", "2.5"),
    ] {
        let mut state = AppState::new();
        run(&mut state, "session.radix");
        edit(&mut state, name, text);
        assert!(run(&mut state, "form.submit").is_empty(), "{name} {text}");
        let form = state.form.as_ref().expect("still open");
        let field = &form.fields[field_index(&state, name)];
        assert_eq!(
            field.error.as_deref(),
            Some("a whole number from 2 to 36"),
            "{name} {text}"
        );
        assert_eq!(state.session.settings(), &SessionSettings::default());
    }
}

#[test]
fn the_edges_of_the_range_are_accepted() {
    let mut state = AppState::new();
    run(&mut state, "session.radix");
    edit(&mut state, "radix_in", "2");
    edit(&mut state, "radix_out", "36");
    run(&mut state, "form.submit");
    assert_eq!(state.session.settings().radix_in, 2);
    assert_eq!(state.session.settings().radix_out, 36);
}

// ---------------------------------------------------------------- the status line

#[test]
fn the_status_line_shows_only_what_is_not_the_default() {
    let mut state = AppState::new();
    assert_eq!(settings_line(&state), "char · normal · real · rad");
    state.session.set_settings(SessionSettings {
        precision: Precision::Mixed,
        digits: Some(12),
        ..SessionSettings::default()
    });
    assert_eq!(
        settings_line(&state),
        "char · normal · real · rad · mixed 12"
    );
    state.session.set_settings(SessionSettings {
        precision: Precision::Approximate,
        ..SessionSettings::default()
    });
    // Without session digits the window's preference (6) is the working value.
    assert_eq!(
        settings_line(&state),
        "char · normal · real · rad · approx 6"
    );
    state.prefs.approximate_digits = 9;
    assert_eq!(
        settings_line(&state),
        "char · normal · real · rad · approx 9"
    );
    // Digits alone, in Exact, are not shown: nothing is approximated by them.
    state.session.set_settings(SessionSettings {
        digits: Some(20),
        ..SessionSettings::default()
    });
    assert_eq!(settings_line(&state), "char · normal · real · rad");
}

#[test]
fn the_status_line_shows_a_base() {
    let mut state = AppState::new();
    state.session.set_settings(SessionSettings {
        radix_out: 2,
        ..SessionSettings::default()
    });
    assert_eq!(
        settings_line(&state),
        "char · normal · real · rad · base 10→2"
    );
    state.session.set_settings(SessionSettings {
        radix_in: 16,
        radix_out: 16,
        ..SessionSettings::default()
    });
    assert_eq!(
        settings_line(&state),
        "char · normal · real · rad · base 16"
    );
    state.session.set_settings(SessionSettings {
        precision: Precision::Mixed,
        digits: Some(6),
        radix_out: 8,
        ..SessionSettings::default()
    });
    assert_eq!(
        settings_line(&state),
        "char · normal · real · rad · mixed 6 · base 10→8"
    );
}
