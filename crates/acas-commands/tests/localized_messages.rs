//! The status messages and form errors of a Spanish window: refusals, the answers of the
//! app's own commands, the file commands, the entry origin and the errors on form fields.

use std::path::PathBuf;

use acas_commands::{Action, AppState, CommandId, Effect, FilePurpose, Lang, Registry, update};
use acas_expr::parser::parse;
use acas_session::{Body, Provenance};

fn registry() -> Registry {
    Registry::builtin().localized(Lang::Es)
}

fn spanish() -> AppState {
    let mut state = AppState::new();
    state.system_lang = Lang::Es;
    state
}

fn with_entry(text: &str) -> AppState {
    let mut state = spanish();
    let expr = parse(text, &state.session.parse_context()).expect("parses");
    let id = state.session.append(expr, None, Provenance::Authored);
    state.highlight = Some(id);
    state
}

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &registry(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn status(state: &AppState) -> String {
    state.status_text(&registry())
}

fn edit(state: &mut AppState, name: &str, text: &str) {
    let form = state.form.as_ref().expect("a form is open");
    let index = form
        .fields
        .iter()
        .position(|f| f.name == name)
        .unwrap_or_else(|| panic!("no field {name}"));
    act(state, Action::FormEdit(index, text.to_string()));
}

#[track_caller]
fn assert_field_error(state: &AppState, name: &str, expected: &str) {
    let form = state.form.as_ref().expect("a form is open");
    let field = form
        .fields
        .iter()
        .find(|f| f.name == name)
        .expect("a field");
    assert_eq!(field.error.as_deref(), Some(expected), "{name}");
}

// ---------------------------------------------------------------- refusals

#[test]
fn a_command_with_no_entry_is_refused() {
    let mut state = spanish();
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.submit");
    assert_eq!(
        status(&state),
        "Simplificar: no hay ninguna entrada resaltada"
    );
}

#[test]
fn a_command_on_a_comment_or_a_declaration_is_refused() {
    let mut state = spanish();
    let id = state
        .session
        .append_all(vec![Body::Comment("nota".to_owned())])[0];
    state.highlight = Some(id);
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.submit");
    assert_eq!(status(&state), "Simplificar: la entrada es un comentario");

    let mut state = with_entry("x :∈ Real");
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.submit");
    assert_eq!(
        status(&state),
        "Simplificar: una declaración no tiene valor"
    );
}

#[test]
fn a_command_outside_its_modes_is_refused() {
    let mut state = spanish();
    run(&mut state, "plot.trace");
    assert_eq!(
        status(&state),
        "Recorrer curva: no disponible en el modo INICIO"
    );
}

#[test]
fn a_second_job_is_refused_while_one_runs() {
    let mut state = with_entry("x + x");
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.submit");
    assert!(state.busy());
    run(&mut state, "algebra.simplify");
    run(&mut state, "form.submit");
    assert_eq!(status(&state), "calculando… (Esc cancela)");
}

// ---------------------------------------------------------------- the app's commands

#[test]
fn undo_redo_and_move_say_when_there_is_nothing_to_do() {
    let mut state = spanish();
    run(&mut state, "edit.undo");
    assert_eq!(status(&state), "No hay nada que deshacer");
    run(&mut state, "edit.redo");
    assert_eq!(status(&state), "No hay nada que rehacer");

    let mut state = with_entry("x");
    run(&mut state, "entry.move_up");
    assert_eq!(status(&state), "Subir entrada: ya es la primera entrada");
    run(&mut state, "entry.move_down");
    assert_eq!(status(&state), "Bajar entrada: ya es la última entrada");
}

#[test]
fn the_theme_and_the_empty_session_are_said_in_spanish() {
    let mut state = spanish();
    run(&mut state, "view.theme");
    assert_eq!(status(&state), "Tema: Claro");
    run(&mut state, "session.copy_text");
    assert_eq!(status(&state), "Copiar sesión: la sesión está vacía");
    run(&mut state, "session.open_recent");
    assert_eq!(status(&state), "No hay archivos recientes");
}

#[test]
fn the_precision_and_radix_forms_say_what_they_set() {
    let mut state = spanish();
    run(&mut state, "session.precision");
    run(&mut state, "form.submit");
    assert_eq!(status(&state), "Precisión: Exacta, cifras predeterminadas");
    run(&mut state, "session.precision");
    edit(&mut state, "digits", "1");
    run(&mut state, "form.submit");
    assert_eq!(status(&state), "Precisión: Exacta, 1 cifra");

    run(&mut state, "session.radix");
    edit(&mut state, "radix_in", "16");
    run(&mut state, "form.submit");
    assert_eq!(status(&state), "Base numérica: entrada 16, salida 10");
}

#[test]
fn saving_the_preferences_says_so() {
    let mut state = spanish();
    run(&mut state, "app.preferences");
    run(&mut state, "form.submit");
    assert_eq!(status(&state), "Preferencias guardadas");
}

// ---------------------------------------------------------------- files

#[test]
fn a_saved_file_and_a_failed_one_are_said_in_spanish() {
    let mut state = with_entry("x");
    run(&mut state, "session.save_as");
    let path = PathBuf::from("/w/a.acas");
    act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(path.clone())),
    );
    act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, path.clone()),
    );
    assert_eq!(status(&state), "Guardado a.acas");
    act(
        &mut state,
        Action::FileFailed(FilePurpose::Save, path, "disk full".to_owned()),
    );
    assert_eq!(status(&state), "Guardar: disk full");
}

// ---------------------------------------------------------------- the entry origin

#[test]
fn a_typed_entry_and_a_typed_target_read_tecleada() {
    let mut state = with_entry("x");
    assert_eq!(status(&state), "tecleada");
    let expr = state.session.entries()[0]
        .expr()
        .expect("an expression")
        .clone();
    let id = state.session.append(
        expr,
        None,
        Provenance::Command {
            command: "algebra.simplify".to_owned(),
            inputs: Vec::new(),
            selection: None,
            args: Default::default(),
            settings: state.session.settings().clone(),
        },
    );
    state.highlight = Some(id);
    assert_eq!(status(&state), "Simplificar(tecleada)");
}

// ---------------------------------------------------------------- form errors

#[test]
fn a_refused_form_says_to_check_it_and_marks_the_field() {
    let mut state = spanish();
    run(&mut state, "declare.variable");
    edit(&mut state, "name", "2");
    run(&mut state, "form.submit");
    assert_eq!(status(&state), "Declarar variable: revisa el formulario");
    assert_field_error(&state, "name", "un nombre de variable");
}

#[test]
fn a_missing_entry_and_a_number_out_of_range_are_marked_in_spanish() {
    let mut state = with_entry("x");
    run(&mut state, "session.radix");
    edit(&mut state, "radix_in", "99");
    run(&mut state, "form.submit");
    assert_field_error(&state, "radix_in", "un número entero de 2 a 36");
    run(&mut state, "form.cancel");

    run(&mut state, "algebra.simplify");
    let target = state.form.as_ref().expect("a form is open").fields[0]
        .name
        .clone();
    edit(&mut state, &target, "#9");
    run(&mut state, "form.submit");
    assert_field_error(&state, &target, "no existe la entrada #9");
}

#[test]
fn a_bound_given_alone_is_marked_in_spanish() {
    let mut state = with_entry("x");
    run(&mut state, "calculus.integrate");
    edit(&mut state, "lower", "0");
    run(&mut state, "form.submit");
    assert_field_error(&state, "upper", "indica los dos límites o ninguno");
}
