//! Forms in Spanish: the labels and choices the window shows, the letters that pick them, and
//! the values the form holds, which stay English.

use std::collections::BTreeSet;
use std::path::PathBuf;

use acas_commands::form::{shown_label, shown_option};
use acas_commands::prefs::LanguagePref;
use acas_commands::{
    Action, AppState, ArgKind, CommandId, Effect, FieldKind, FormField, Lang, Registry, update,
};
use acas_expr::parser::parse;
use acas_session::Provenance;

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &Registry::builtin(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn with_entry(lang: Lang, text: &str) -> AppState {
    let mut state = AppState::new();
    state.system_lang = lang;
    let expr = parse(text, &state.session.parse_context()).expect("parses");
    let id = state.session.append(expr, None, Provenance::Authored);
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

fn field<'a>(state: &'a AppState, name: &str) -> &'a FormField {
    &state.form.as_ref().expect("a form is open").fields[field_index(state, name)]
}

fn edit(state: &mut AppState, name: &str, text: &str) {
    let index = field_index(state, name);
    act(state, Action::FormEdit(index, text.to_string()));
}

/// The id form of an English label: `Time limit (s)` → `time-limit-s`.
fn slug(label: &str) -> String {
    let words: Vec<String> = label
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    words.join("-")
}

/// Choice labels shown as they are in every language: language names and font names.
fn is_name(label: &str) -> bool {
    label == "English US" || label == "Spanish ES" || label.ends_with("Math")
}

/// Every form the commands open: the fields of each.
fn every_form() -> Vec<Vec<FormField>> {
    let mut forms = Vec::new();
    let mut ids: Vec<String> = Registry::builtin()
        .iter()
        .map(|spec| spec.id.as_str().to_owned())
        .filter(|id| !id.starts_with("form."))
        .collect();
    ids.sort();
    for text in ["x^2 = 1", "[cos(t), sin(t)]"] {
        for id in &ids {
            let mut state = with_entry(Lang::En, text);
            state.recent = vec![PathBuf::from("/w/a.acas")];
            // The recent-files form opens over a saved session only.
            if id == "session.open_recent" {
                state.saved_revision = state.session.revision();
            }
            run(&mut state, id);
            let Some(form) = state.form.as_ref() else {
                continue;
            };
            forms.push(form.fields.clone());
            // A size form opens a second one with the components.
            if id == "declare.vector" || id == "declare.matrix" {
                run(&mut state, "form.submit");
                forms.push(state.form.as_ref().expect("components").fields.clone());
            }
        }
    }
    forms
}

/// The field labels and the choices of the question about a file's unreadable parts, which
/// needs a damaged file to open.
const UNREADABLE_LABELS: [&str; 2] = ["Unreadable entries", "Unreadable parts"];
const UNREADABLE_CHOICES: [&str; 3] = ["Keep as comments", "Ignore", "Cancel"];

fn translated(field: &FormField) -> bool {
    !field.name.starts_with("sub:") && !field.name.starts_with("e:")
}

#[test]
fn every_form_label_and_choice_has_a_spanish_message() {
    let mut labels: BTreeSet<String> = UNREADABLE_LABELS.map(slug).into_iter().collect();
    let mut choices: BTreeSet<String> = UNREADABLE_CHOICES.map(slug).into_iter().collect();
    for fields in every_form() {
        for field in fields.iter().filter(|field| translated(field)) {
            // The parameter range's labels name the parameter.
            if !(field.label.ends_with(" min") || field.label.ends_with(" max")) {
                labels.insert(slug(&field.label));
            }
            let FieldKind::Arg(ArgKind::Choice { options, .. }) = &field.kind else {
                continue;
            };
            if field.name == "file" {
                continue;
            }
            choices.extend(
                options
                    .iter()
                    .filter(|option| !is_name(&option.label))
                    .map(|option| slug(&option.label)),
            );
        }
    }
    for label in &labels {
        let id = format!("label-{label}");
        assert!(acas_i18n::has(Lang::Es, &id), "{id}");
    }
    for choice in &choices {
        let id = format!("choice-{choice}");
        assert!(acas_i18n::has(Lang::Es, &id), "{id}");
        assert!(acas_i18n::attribute(Lang::Es, &id, "key").is_some(), "{id}");
    }
    // The plot options' bounds are not the range form's parameter labels.
    for bound in ["x-min", "x-max", "y-min", "y-max"] {
        labels.insert(bound.to_owned());
    }
    for id in acas_i18n::ids(Lang::Es) {
        if let Some(label) = id.strip_prefix("label-") {
            assert!(labels.contains(label), "{id}");
        }
        if let Some(choice) = id.strip_prefix("choice-") {
            assert!(choices.contains(choice), "{id}");
        }
    }
}

#[test]
fn spanish_letters_are_unique_in_each_field_and_in_their_labels() {
    for fields in every_form() {
        for field in &fields {
            let FieldKind::Arg(ArgKind::Choice { options, .. }) = &field.kind else {
                continue;
            };
            let mut letters = BTreeSet::new();
            for option in options {
                let (label, letter) = shown_option(Lang::Es, field, option);
                let letter = letter.to_ascii_lowercase();
                assert!(letter.is_ascii_alphanumeric(), "{label}");
                assert!(letters.insert(letter), "{}: {label} {letter}", field.name);
                if letter.is_ascii_alphabetic() && !is_name(&label) {
                    assert!(label.to_lowercase().contains(letter), "{label} {letter}");
                }
            }
        }
    }
}

#[test]
fn english_shows_the_labels_and_letters_the_form_holds() {
    for fields in every_form() {
        for field in &fields {
            assert_eq!(shown_label(Lang::En, field), field.label);
            if let FieldKind::Arg(ArgKind::Choice { options, .. }) = &field.kind {
                for option in options {
                    assert_eq!(
                        shown_option(Lang::En, field, option),
                        (option.label.clone(), option.letter)
                    );
                }
            }
        }
    }
}

#[test]
fn a_variable_named_like_a_label_is_not_translated() {
    let mut state = with_entry(Lang::Es, "value + x");
    state.prefs.language = LanguagePref::EsEs;
    run(&mut state, "algebra.substitute");
    let form = state.form.as_ref().expect("a form is open");
    for field in form.fields.iter().filter(|f| f.name.starts_with("sub:")) {
        assert_eq!(shown_label(Lang::Es, field), field.label);
    }
}

#[test]
fn spanish_letters_pick_the_choices_and_the_values_stay_english() {
    let mut state = with_entry(Lang::Es, "x^2");
    run(&mut state, "app.preferences");
    assert_eq!(field(&state, "simplify_first").text, "No");
    edit(&mut state, "simplify_first", "s");
    assert_eq!(field(&state, "simplify_first").text, "Yes");
    edit(&mut state, "theme", "o");
    assert_eq!(field(&state, "theme").text, "Dark");
    run(&mut state, "form.submit");
    assert!(state.prefs.simplify_first);
}

#[test]
fn an_english_letter_the_spanish_form_does_not_show_picks_nothing() {
    let mut state = with_entry(Lang::Es, "x^2");
    run(&mut state, "app.preferences");
    edit(&mut state, "simplify_first", "y");
    assert_eq!(field(&state, "simplify_first").text, "No");
}

#[test]
fn a_spanish_form_appends_the_same_entry_as_an_english_one() {
    let entry = |lang: Lang, letter: &str| {
        let mut state = with_entry(lang, "1/x");
        run(&mut state, "calculus.limit");
        // The direction is the last field, so its letter submits the form.
        edit(&mut state, "direction", letter);
        assert!(state.form.is_none(), "{letter}");
        let last = state.session.entries().last().expect("an entry");
        (last.body.clone(), last.provenance.clone())
    };
    assert_eq!(entry(Lang::Es, "i"), entry(Lang::En, "l"));
}
