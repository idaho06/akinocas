//! The preferences form: File ▸ Preferences…
//! opens a form with the current preferences, and its submit replaces them and asks the app to
//! save and apply them; the session does not change.

use acas_commands::prefs::{CopyFormat, LanguagePref, MATH_FONTS};
use acas_commands::{
    Action, AppState, ArgKind, CommandId, Effect, FieldKind, Mode, Preferences, Registry, Theme,
    update,
};
use acas_engine::EvalOrder;
use acas_expr::parser::InputMode;
use acas_session::AngleUnit;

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

#[test]
fn preferences_is_available() {
    assert!(Registry::builtin().is_available("app.preferences"));
}

#[test]
fn the_form_shows_the_current_preferences() {
    let mut state = AppState::new();
    state.prefs.approximate_digits = 9;
    state.prefs.simplify_first = true;
    assert!(run(&mut state, "app.preferences").is_empty());
    assert_eq!(state.mode, Mode::Form);
    let form = state.form.as_ref().unwrap();
    assert_eq!(form.command.as_str(), "app.preferences");
    let s = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(
        texts(&state),
        [
            s("input_mode", "Input mode", "Character"),
            s("implicit_mul", "Multiplication", "Normal"),
            s("domain", "Domain", "Real"),
            s("angle_unit", "Angles", "Radian"),
            s("math_font", "Math font", "STIX Two Math"),
            s("theme", "Theme", "System"),
            s("language", "Language", "Auto"),
            s("simplify_first", "Simplify before plotting", "Yes"),
            s("evaluation_order", "Evaluation order", "Innermost first"),
            s("copy_format", "Default copy entry format", "LaTeX"),
            s("approximate_digits", "Digits", "9"),
            s("math_size", "Math size", "22"),
            s("time_limit_seconds", "Time limit (s)", "30"),
        ]
    );
}

#[test]
fn the_choices_have_their_letters() {
    let mut state = AppState::new();
    run(&mut state, "app.preferences");
    let o = |pairs: &[(&str, char)]| -> Vec<(String, char)> {
        pairs.iter().map(|(l, c)| (l.to_string(), *c)).collect()
    };
    assert_eq!(
        options(&state, "input_mode"),
        o(&[("Character", 'c'), ("Word", 'w')])
    );
    assert_eq!(
        options(&state, "implicit_mul"),
        o(&[("Normal", 'n'), ("Tight", 't')])
    );
    assert_eq!(
        options(&state, "domain"),
        o(&[("Real", 'r'), ("Complex", 'c')])
    );
    assert_eq!(
        options(&state, "angle_unit"),
        o(&[("Radian", 'r'), ("Degree", 'd')])
    );
    assert_eq!(
        options(&state, "simplify_first"),
        o(&[("No", 'n'), ("Yes", 'y')])
    );
    let fonts: Vec<(String, char)> = MATH_FONTS
        .iter()
        .zip(['1', '2', '3'])
        .map(|(f, c)| (f.to_string(), c))
        .collect();
    assert_eq!(options(&state, "math_font"), fonts);
    assert_eq!(
        options(&state, "evaluation_order"),
        o(&[("Whole", 'w'), ("Innermost first", 'i')])
    );
    assert_eq!(
        options(&state, "copy_format"),
        o(&[
            ("LaTeX", 'l'),
            ("MathML", 'm'),
            ("Text", 't'),
            ("LibreOffice formula", 'o')
        ])
    );
    assert_eq!(
        options(&state, "theme"),
        o(&[("System", 's'), ("Light", 'l'), ("Dark", 'd')])
    );
    assert_eq!(
        options(&state, "language"),
        o(&[("Auto", 'a'), ("English US", 'e'), ("Spanish ES", 's')])
    );
}

#[test]
fn submitting_replaces_the_preferences_and_asks_to_save_them() {
    let mut state = AppState::new();
    let settings_before = state.session.settings().clone();
    run(&mut state, "app.preferences");
    edit(&mut state, "input_mode", "w");
    edit(&mut state, "angle_unit", "d");
    edit(&mut state, "math_font", "2");
    edit(&mut state, "theme", "d");
    edit(&mut state, "language", "s");
    edit(&mut state, "simplify_first", "y");
    edit(&mut state, "approximate_digits", "12");
    edit(&mut state, "math_size", "30");
    edit(&mut state, "time_limit_seconds", "5");
    edit(&mut state, "evaluation_order", "w");
    edit(&mut state, "copy_format", "o");
    let effects = run(&mut state, "form.submit");
    let want = Preferences {
        session_defaults: acas_session::SessionSettings {
            input_mode: InputMode::Word,
            angle_unit: AngleUnit::Degree,
            ..Default::default()
        },
        approximate_digits: 12,
        copy_format: CopyFormat::LibreOffice,
        math_font: "Latin Modern Math".into(),
        math_size: 30,
        theme: Theme::Dark,
        language: LanguagePref::EsEs,
        time_limit_seconds: 5,
        evaluation_order: EvalOrder::Whole,
        simplify_first: true,
    };
    assert_eq!(effects, [Effect::SavePreferences(want.clone())]);
    assert_eq!(state.prefs, want);
    assert_eq!(state.form, None);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(
        state.status_text(&Registry::builtin()),
        "Preferencias guardadas"
    );
    assert_eq!(
        state.session.settings(),
        &settings_before,
        "the session itself does not change"
    );
    assert!(!state.dirty());
}

#[test]
fn each_language_choice_is_kept_and_shown_again() {
    for (letter, language, label) in [
        ("a", LanguagePref::Auto, "Auto"),
        ("e", LanguagePref::EnUs, "English US"),
        ("s", LanguagePref::EsEs, "Spanish ES"),
    ] {
        let mut state = AppState::new();
        run(&mut state, "app.preferences");
        edit(&mut state, "language", letter);
        run(&mut state, "form.submit");
        assert_eq!(state.prefs.language, language);
        run(&mut state, "app.preferences");
        let index = field_index(&state, "language");
        assert_eq!(state.form.as_ref().unwrap().fields[index].text, label);
    }
}

#[test]
fn submitting_unchanged_keeps_the_preferences() {
    let mut state = AppState::new();
    run(&mut state, "app.preferences");
    let effects = run(&mut state, "form.submit");
    assert_eq!(effects, [Effect::SavePreferences(Preferences::default())]);
}

#[test]
fn a_bad_number_keeps_the_form_open_with_an_error() {
    for (name, text, error) in [
        ("approximate_digits", "0", "a whole number from 1 to 100"),
        ("approximate_digits", "six", "a whole number from 1 to 100"),
        ("math_size", "49", "a whole number from 10 to 48"),
        ("time_limit_seconds", "0", "a whole number from 1 to 3600"),
    ] {
        let mut state = AppState::new();
        run(&mut state, "app.preferences");
        edit(&mut state, name, text);
        assert!(run(&mut state, "form.submit").is_empty(), "{name}");
        let form = state.form.as_ref().expect("still open");
        let field = &form.fields[field_index(&state, name)];
        assert_eq!(field.error.as_deref(), Some(error), "{name} {text}");
        assert_eq!(state.prefs, Preferences::default(), "{name}");
    }
}

#[test]
fn escape_leaves_the_preferences_alone() {
    let mut state = AppState::new();
    run(&mut state, "app.preferences");
    edit(&mut state, "approximate_digits", "12");
    assert!(run(&mut state, "form.cancel").is_empty());
    assert_eq!(state.prefs, Preferences::default());
    assert_eq!(state.form, None);
}

#[test]
fn the_new_digits_reach_the_approximate_form() {
    let mut state = AppState::new();
    let expr = acas_expr::parser::parse("2^(1/2)", &state.session.parse_context()).unwrap();
    let id = state
        .session
        .append(expr, None, acas_session::Provenance::Authored);
    state.highlight = Some(id);
    run(&mut state, "app.preferences");
    edit(&mut state, "approximate_digits", "15");
    run(&mut state, "form.submit");
    run(&mut state, "algebra.approximate");
    let index = field_index(&state, "digits");
    assert_eq!(state.form.as_ref().unwrap().fields[index].text, "15");
}

// ---------------------------------------------------------------- reset

/// A way back to the defaults. File ▸ Reset preferences asks first, then applies and saves
/// the defaults.
#[test]
fn reset_asks_first() {
    let mut state = AppState::new();
    assert!(run(&mut state, "app.reset_preferences").is_empty());
    assert_eq!(state.mode, Mode::Form);
    let form = state.form.as_ref().expect("a form");
    assert_eq!(form.command.as_str(), "app.reset_preferences");
    assert_eq!(
        texts(&state),
        [(
            "answer".to_string(),
            "Reset to the defaults".to_string(),
            "Reset".to_string()
        )]
    );
    assert_eq!(
        options(&state, "answer"),
        [("Reset".to_string(), 'r'), ("Cancel".to_string(), 'c')]
    );
}

#[test]
fn reset_sets_and_saves_the_defaults() {
    let mut state = AppState::new();
    state.prefs.approximate_digits = 12;
    state.prefs.math_font = "Latin Modern Math".into();
    let settings = state.session.settings().clone();
    run(&mut state, "app.reset_preferences");
    let effects = run(&mut state, "form.submit");
    assert_eq!(effects, [Effect::SavePreferences(Preferences::default())]);
    assert_eq!(state.prefs, Preferences::default());
    assert_eq!(state.form, None);
    assert_eq!(state.status_text(&Registry::builtin()), "Preferences reset");
    assert_eq!(state.session.settings(), &settings);
}

#[test]
fn cancel_keeps_the_preferences() {
    let mut state = AppState::new();
    state.prefs.approximate_digits = 12;
    run(&mut state, "app.reset_preferences");
    edit(&mut state, "answer", "c");
    assert!(run(&mut state, "form.submit").is_empty());
    assert_eq!(state.prefs.approximate_digits, 12);
    assert_eq!(state.form, None);
}

#[test]
fn reset_is_in_the_file_menu_and_the_palette() {
    let registry = Registry::builtin();
    assert!(registry.is_available("app.reset_preferences"));
    assert!(
        registry
            .palette_matches("reset pref", Mode::Home)
            .iter()
            .any(|c| c.id.as_str() == "app.reset_preferences")
    );
}
