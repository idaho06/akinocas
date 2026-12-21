//! The file commands: New, Open, Open recent, Save, Save as and Quit, the unsaved-changes form,
//! the question about a file with unreadable parts and the recent-file list. The runtime is
//! played by hand: each test answers the effects with the actions the app would send.

use std::path::{Path, PathBuf};

use std::sync::{Arc, mpsc::channel};

use acas_commands::{
    Action, AppState, CommandId, Effect, FieldKind, FilePurpose, FileRequest, FormField, JobId,
    McpOp, McpRequest, McpRequestKind, Mode, RECENT_LIMIT, Registry, ReplyTx, remember, update,
};
use acas_engine::{EngineOutput, SimplifyOptions};
use acas_expr::build::sym;
use acas_expr::parser::{InputMode, parse};
use acas_session::{Body, Provenance, Session};
use serde_json::{Value, json};

// ---------------------------------------------------------------- helpers

fn registry() -> Registry {
    Registry::builtin()
}

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &registry(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn author(state: &mut AppState, text: &str) {
    let expr = parse(text, &state.session.parse_context()).expect("parses");
    let id = state
        .session
        .append(expr, Some(text.to_string()), Provenance::Authored);
    state.highlight = Some(id);
}

/// A clean state holding `x + 1`, saved as `/w/a.acas`.
fn saved_state() -> AppState {
    let mut state = AppState::new();
    author(&mut state, "x + 1");
    save_as(&mut state, "/w/a.acas");
    assert!(!state.dirty());
    state
}

fn status(state: &AppState) -> String {
    state.status_text(&registry())
}

fn p(path: &str) -> PathBuf {
    PathBuf::from(path)
}

/// Runs Save as, chooses `path` and reports the write done.
fn save_as(state: &mut AppState, path: &str) {
    run(state, "session.save_as");
    let effects = act(state, Action::FileChosen(FilePurpose::Save, Some(p(path))));
    let [Effect::WriteFile { path: written, .. }] = effects.as_slice() else {
        panic!("expected one write: {effects:?}");
    };
    act(
        state,
        Action::FileWritten(FilePurpose::Save, written.clone()),
    );
}

/// The text of a session file holding `texts` as typed entries.
fn file_text(texts: &[&str]) -> String {
    let mut s = Session::new();
    for text in texts {
        let expr = parse(text, &s.parse_context()).expect("parses");
        s.append(expr, None, Provenance::Authored);
    }
    s.to_json().expect("serializes")
}

/// Picks `choice` (`Save`, `Discard`, `Cancel`) in the unsaved form by its letter, as a key
/// press does — which submits the single-field form at once, so no Enter follows.
fn answer(state: &mut AppState, choice: &str) -> Vec<Effect> {
    pick(state, "answer", &choice[..1].to_lowercase())
}

/// Picks the option `letter` of the open form's field `name`, as a key press does.
fn pick(state: &mut AppState, name: &str, letter: &str) -> Vec<Effect> {
    let form = state.form.as_ref().expect("a form is open");
    let index = form
        .fields
        .iter()
        .position(|f| f.name == name)
        .unwrap_or_else(|| panic!("a field {name}: {form:?}"));
    act(state, Action::FormEdit(index, letter.to_string()))
}

/// The labels and letters of a choice field's options.
fn choices(field: &FormField) -> Vec<(&str, char)> {
    let FieldKind::Arg(acas_commands::ArgKind::Choice { options, .. }) = &field.kind else {
        panic!("a choice field: {field:?}");
    };
    options
        .iter()
        .map(|o| (o.label.as_str(), o.letter))
        .collect()
}

fn assert_unsaved_form(state: &AppState, command: &str) {
    assert_eq!(state.mode, Mode::Form);
    let form = state.form.as_ref().expect("a form is open");
    assert_eq!(form.command.as_str(), command);
    assert_eq!(form.fields.len(), 1);
    let field = &form.fields[0];
    assert_eq!(field.name, "answer");
    assert_eq!(field.label, "Unsaved changes");
    assert_eq!(field.text, "Save");
    assert_eq!(
        choices(field),
        [("Save", 's'), ("Discard", 'd'), ("Cancel", 'c')]
    );
}

/// Starts an engine job so the state is busy.
fn make_busy(state: &mut AppState) {
    run(state, "algebra.simplify");
    let effects = run(state, "form.submit");
    assert!(matches!(effects.as_slice(), [Effect::RunEngine(..)]));
    assert!(state.busy());
}

// ---------------------------------------------------------------- dirty and title

#[test]
fn a_new_state_is_clean_and_untitled() {
    let state = AppState::new();
    assert!(!state.dirty());
    assert_eq!(state.file, None);
    assert_eq!(state.title(), "AkinoCAS");
}

#[test]
fn an_edit_makes_it_dirty_and_the_title_says_so() {
    let mut state = AppState::new();
    author(&mut state, "x");
    assert!(state.dirty());
    assert_eq!(state.title(), "AkinoCAS *");
}

#[test]
fn the_title_names_the_file() {
    let mut state = saved_state();
    assert_eq!(state.title(), "AkinoCAS — a.acas");
    author(&mut state, "y");
    assert_eq!(state.title(), "AkinoCAS — a.acas *");
}

#[test]
fn undoing_back_to_the_saved_state_is_still_dirty() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "edit.undo");
    assert!(
        state.dirty(),
        "undoing back to the saved state keeps the session dirty"
    );
}

// ---------------------------------------------------------------- save and save as

#[test]
fn save_with_no_file_asks_for_one() {
    let mut state = AppState::new();
    author(&mut state, "x");
    assert_eq!(
        run(&mut state, "session.save"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::Save,
            suggested: None
        })]
    );
}

#[test]
fn save_as_suggests_the_current_file() {
    let mut state = saved_state();
    assert_eq!(
        run(&mut state, "session.save_as"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::Save,
            suggested: Some(p("/w/a.acas"))
        })]
    );
}

#[test]
fn a_chosen_path_is_written_with_the_sessions_json() {
    let mut state = AppState::new();
    author(&mut state, "x + 1");
    run(&mut state, "session.save");
    let effects = act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(p("/w/b.acas"))),
    );
    assert_eq!(
        effects,
        [Effect::WriteFile {
            path: p("/w/b.acas"),
            text: state.session.to_json().expect("serializes"),
            purpose: FilePurpose::Save
        }]
    );
    assert!(state.dirty(), "not saved until the write is done");
}

#[test]
fn a_path_with_no_extension_gets_acas() {
    let mut state = AppState::new();
    run(&mut state, "session.save");
    let effects = act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(p("/w/notes"))),
    );
    assert!(
        matches!(effects.as_slice(), [Effect::WriteFile { path, .. }] if path == Path::new("/w/notes.acas")),
        "{effects:?}"
    );
}

#[test]
fn a_finished_write_marks_saved_remembers_and_says_so() {
    let mut state = AppState::new();
    author(&mut state, "x");
    run(&mut state, "session.save");
    act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(p("/w/b.acas"))),
    );
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, p("/w/b.acas")),
    );
    assert_eq!(effects, [Effect::SaveRecent(vec![p("/w/b.acas")])]);
    assert_eq!(state.file, Some(p("/w/b.acas")));
    assert!(!state.dirty());
    assert_eq!(state.recent, [p("/w/b.acas")]);
    assert_eq!(status(&state), "Saved b.acas");
}

#[test]
fn save_with_a_file_writes_it_at_once() {
    let mut state = saved_state();
    author(&mut state, "y");
    assert_eq!(
        run(&mut state, "session.save"),
        [Effect::WriteFile {
            path: p("/w/a.acas"),
            text: state.session.to_json().expect("serializes"),
            purpose: FilePurpose::Save
        }]
    );
}

#[test]
fn an_edit_during_the_write_stays_dirty() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "session.save");
    author(&mut state, "z");
    act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, p("/w/a.acas")),
    );
    assert!(
        state.dirty(),
        "the saved revision is the one that was written"
    );
}

/// A dirty state, saved as `/w/a.acas`, whose second save is written but not yet reported done.
fn save_in_flight() -> AppState {
    let mut state = saved_state();
    author(&mut state, "y");
    let effects = run(&mut state, "session.save");
    assert!(
        matches!(effects.as_slice(), [Effect::WriteFile { .. }]),
        "{effects:?}"
    );
    state
}

/// The late result of the save that was in flight when the session was replaced.
fn late_save_result(state: &mut AppState) -> Vec<Effect> {
    act(
        state,
        Action::FileWritten(FilePurpose::Save, p("/w/a.acas")),
    )
}

#[test]
fn a_late_save_result_does_not_bind_the_old_file_to_an_opened_session() {
    let mut state = save_in_flight();
    act(
        &mut state,
        Action::FileRead(p("/w/b.acas"), file_text(&["a", "b"])),
    );
    assert!(late_save_result(&mut state).is_empty());
    assert_eq!(state.file, Some(p("/w/b.acas")));
    assert!(!state.dirty());
    assert_eq!(state.recent, [p("/w/b.acas"), p("/w/a.acas")]);
}

#[test]
fn a_late_save_result_does_not_bind_the_old_file_to_a_new_session() {
    let mut state = save_in_flight();
    run(&mut state, "session.new");
    answer(&mut state, "Discard");
    assert_eq!(state.file, None);
    assert!(late_save_result(&mut state).is_empty());
    assert_eq!(state.file, None);
    assert!(!state.dirty());
}

#[test]
fn a_late_save_result_does_not_bind_the_old_file_after_an_mcp_reset() {
    let mut state = save_in_flight();
    mcp(&mut state, McpRequestKind::Reset);
    assert_eq!(state.file, None);
    assert!(late_save_result(&mut state).is_empty());
    assert_eq!(state.file, None);
    assert!(!state.dirty());
}

#[test]
fn a_late_save_result_does_not_run_the_waiting_command() {
    let mut state = save_in_flight();
    // Quit waits for the write; replacing the session drops the wait.
    run(&mut state, "app.quit");
    answer(&mut state, "Save");
    act(
        &mut state,
        Action::FileRead(p("/w/b.acas"), file_text(&["a"])),
    );
    let effects = late_save_result(&mut state);
    assert!(!effects.contains(&Effect::Quit), "{effects:?}");
    assert_eq!(state.file, Some(p("/w/b.acas")));
}

#[test]
fn a_cancelled_dialog_changes_nothing() {
    let mut state = AppState::new();
    author(&mut state, "x");
    run(&mut state, "session.save");
    assert!(act(&mut state, Action::FileChosen(FilePurpose::Save, None)).is_empty());
    assert!(state.dirty());
    assert_eq!(state.file, None);
}

#[test]
fn a_failed_write_says_why_and_stays_dirty() {
    let mut state = AppState::new();
    author(&mut state, "x");
    run(&mut state, "session.save");
    act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(p("/w/b.acas"))),
    );
    let effects = act(
        &mut state,
        Action::FileFailed(FilePurpose::Save, p("/w/b.acas"), "disk full".into()),
    );
    assert!(effects.is_empty());
    assert_eq!(status(&state), "Save: disk full");
    assert!(state.dirty());
    assert_eq!(state.file, None);
}

#[test]
fn save_is_allowed_while_busy() {
    let mut state = saved_state();
    author(&mut state, "x + x");
    make_busy(&mut state);
    assert!(matches!(
        run(&mut state, "session.save").as_slice(),
        [Effect::WriteFile { .. }]
    ));
}

// ---------------------------------------------------------------- open

#[test]
fn open_asks_for_a_file() {
    let mut state = AppState::new();
    assert_eq!(
        run(&mut state, "session.open"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::Open,
            suggested: None
        })]
    );
    assert_eq!(
        act(
            &mut state,
            Action::FileChosen(FilePurpose::Open, Some(p("/w/c.acas")))
        ),
        [Effect::ReadFile(p("/w/c.acas"))]
    );
}

#[test]
fn a_read_file_replaces_the_session() {
    let mut state = AppState::new();
    let effects = act(
        &mut state,
        Action::FileRead(p("/w/c.acas"), file_text(&["a", "b + 1"])),
    );
    assert_eq!(effects, [Effect::SaveRecent(vec![p("/w/c.acas")])]);
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(state.file, Some(p("/w/c.acas")));
    assert!(!state.dirty());
    assert_eq!(state.highlight, None);
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(status(&state), "Opened c.acas");
    assert_eq!(state.title(), "AkinoCAS — c.acas");
}

#[test]
fn opening_resets_the_plot_state() {
    let mut state = AppState::new();
    state.plot.trace = true;
    state.plot.current = 3;
    act(
        &mut state,
        Action::FileRead(p("/w/c.acas"), file_text(&["a"])),
    );
    assert!(!state.plot.trace);
    assert_eq!(state.plot.current, 0);
}

#[test]
fn an_open_cannot_be_undone() {
    let mut state = saved_state();
    act(
        &mut state,
        Action::FileRead(p("/w/c.acas"), file_text(&["a", "b"])),
    );
    assert_eq!(state.session.entries().len(), 2);
    run(&mut state, "edit.undo");
    assert_eq!(state.session.entries().len(), 2, "the opened entries stay");
    assert_eq!(status(&state), "Nothing to undo");
    assert_eq!(state.file, Some(p("/w/c.acas")));
    assert!(!state.dirty());
}

#[test]
fn an_unreadable_file_says_why_and_changes_nothing() {
    let mut state = saved_state();
    let effects = act(
        &mut state,
        Action::FileRead(p("/w/c.acas"), "not json".into()),
    );
    assert!(effects.is_empty());
    assert!(status(&state).starts_with("Open: "), "{}", status(&state));
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.file, Some(p("/w/a.acas")));
}

#[test]
fn a_failed_read_says_why() {
    let mut state = AppState::new();
    act(
        &mut state,
        Action::FileFailed(FilePurpose::Open, p("/w/c.acas"), "not found".into()),
    );
    assert_eq!(status(&state), "Open: not found");
}

// ---------------------------------------------------------------- new

#[test]
fn new_gives_an_empty_clean_session_with_the_preferred_settings() {
    let mut state = saved_state();
    state.prefs.session_defaults.input_mode = InputMode::Word;
    assert!(run(&mut state, "session.new").is_empty());
    assert!(state.session.entries().is_empty());
    assert_eq!(state.session.settings().input_mode, InputMode::Word);
    assert_eq!(state.file, None);
    assert!(!state.dirty());
    assert_eq!(state.highlight, None);
    assert_eq!(state.title(), "AkinoCAS");
}

#[test]
fn new_cannot_be_undone() {
    let mut state = saved_state();
    run(&mut state, "session.new");
    let entries = state.session.entries().len();
    let file = state.file.clone();
    run(&mut state, "edit.undo");
    assert_eq!(
        state.session.entries().len(),
        entries,
        "the new entries stay"
    );
    assert_eq!(status(&state), "Nothing to undo");
    assert_eq!(state.file, file);
    assert!(!state.dirty());
}

// ---------------------------------------------------------------- busy

#[test]
fn new_open_and_quit_are_refused_while_busy() {
    for id in [
        "session.new",
        "session.open",
        "session.open_recent",
        "app.quit",
    ] {
        let mut state = saved_state();
        author(&mut state, "x + x");
        state.saved_revision = state.session.revision();
        make_busy(&mut state);
        assert!(run(&mut state, id).is_empty(), "{id}");
        assert!(
            status(&state).contains("Esc cancels"),
            "{id}: {}",
            status(&state)
        );
        assert_eq!(state.form, None, "{id}");
    }
    let mut state = AppState::new();
    author(&mut state, "x + x");
    make_busy(&mut state);
    assert!(act(&mut state, Action::CloseRequested).is_empty());
    assert!(status(&state).contains("Esc cancels"));
}

// ---------------------------------------------------------------- quit and close

#[test]
fn quit_and_close_with_no_changes_quit_at_once() {
    let mut state = saved_state();
    assert_eq!(run(&mut state, "app.quit"), [Effect::Quit]);
    let mut state = AppState::new();
    assert_eq!(act(&mut state, Action::CloseRequested), [Effect::Quit]);
}

#[test]
fn quit_with_changes_asks_first() {
    let mut state = saved_state();
    author(&mut state, "y");
    assert!(run(&mut state, "app.quit").is_empty());
    assert_unsaved_form(&state, "app.quit");
}

#[test]
fn closing_the_window_with_changes_asks_as_quit() {
    let mut state = saved_state();
    author(&mut state, "y");
    assert!(act(&mut state, Action::CloseRequested).is_empty());
    assert_unsaved_form(&state, "app.quit");
}

#[test]
fn discard_quits() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    assert_eq!(answer(&mut state, "Discard"), [Effect::Quit]);
}

#[test]
fn the_option_letter_alone_submits_and_closes_the_unsaved_form() {
    // The unsaved form has a single choice field, so the option letter accepts it.
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    assert_unsaved_form(&state, "app.quit");
    assert_eq!(answer(&mut state, "Discard"), [Effect::Quit]);
    assert!(state.form.is_none());
    assert_eq!(state.mode, Mode::Home);
}

#[test]
fn cancel_closes_the_form_and_stays() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    assert!(answer(&mut state, "Cancel").is_empty());
    assert_eq!(state.form, None);
    assert_eq!(state.mode, Mode::Home);
    assert!(state.dirty());
}

#[test]
fn escape_on_the_form_stays_too() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    assert!(run(&mut state, "form.cancel").is_empty());
    assert_eq!(state.form, None);
}

#[test]
fn save_then_quits_once_the_write_is_done() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    let effects = answer(&mut state, "Save");
    assert!(
        matches!(effects.as_slice(), [Effect::WriteFile { path, .. }] if path == Path::new("/w/a.acas")),
        "{effects:?}"
    );
    assert_eq!(state.form, None);
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, p("/w/a.acas")),
    );
    assert_eq!(
        effects,
        [Effect::SaveRecent(vec![p("/w/a.acas")]), Effect::Quit]
    );
}

#[test]
fn save_with_no_file_asks_then_quits() {
    let mut state = AppState::new();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    assert!(matches!(
        answer(&mut state, "Save").as_slice(),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::Save,
            ..
        })]
    ));
    act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(p("/w/n.acas"))),
    );
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, p("/w/n.acas")),
    );
    assert_eq!(effects.last(), Some(&Effect::Quit));
}

#[test]
fn a_cancelled_dialog_or_failed_save_does_not_quit() {
    let mut state = AppState::new();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    answer(&mut state, "Save");
    act(&mut state, Action::FileChosen(FilePurpose::Save, None));
    // a later unrelated save must not quit either
    run(&mut state, "session.save");
    act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(p("/w/n.acas"))),
    );
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, p("/w/n.acas")),
    );
    assert!(!effects.contains(&Effect::Quit), "{effects:?}");

    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "app.quit");
    answer(&mut state, "Save");
    act(
        &mut state,
        Action::FileFailed(FilePurpose::Save, p("/w/a.acas"), "read-only".into()),
    );
    assert_eq!(status(&state), "Save: read-only");
    run(&mut state, "session.save");
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, p("/w/a.acas")),
    );
    assert!(!effects.contains(&Effect::Quit), "{effects:?}");
}

// ---------------------------------------------------------------- new / open with changes

#[test]
fn new_and_open_with_changes_ask_first() {
    for id in ["session.new", "session.open"] {
        let mut state = saved_state();
        author(&mut state, "y");
        assert!(run(&mut state, id).is_empty(), "{id}");
        assert_unsaved_form(&state, id);
    }
}

#[test]
fn discard_then_new_clears_the_session() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "session.new");
    assert!(answer(&mut state, "Discard").is_empty());
    assert!(state.session.entries().is_empty());
    assert!(!state.dirty());
}

#[test]
fn discard_then_open_asks_for_a_file() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "session.open");
    assert_eq!(
        answer(&mut state, "Discard"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::Open,
            suggested: None
        })]
    );
}

#[test]
fn save_then_open_asks_once_the_write_is_done() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "session.open");
    answer(&mut state, "Save");
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, p("/w/a.acas")),
    );
    assert_eq!(
        effects.last(),
        Some(&Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::Open,
            suggested: None
        }))
    );
}

// ---------------------------------------------------------------- recent files

#[test]
fn remember_puts_a_path_first_without_duplicates_and_caps_the_list() {
    let mut recent = vec![p("/a"), p("/b"), p("/c")];
    remember(&mut recent, Path::new("/b"));
    assert_eq!(recent, [p("/b"), p("/a"), p("/c")]);
    for i in 0..20 {
        remember(&mut recent, &p(&format!("/f{i}")));
    }
    assert_eq!(recent.len(), RECENT_LIMIT);
    assert_eq!(recent[0], p("/f19"));
    assert_eq!(RECENT_LIMIT, 10);
}

#[test]
fn open_recent_with_no_recent_file_says_so() {
    let mut state = AppState::new();
    assert!(run(&mut state, "session.open_recent").is_empty());
    assert_eq!(status(&state), "No recent files");
    assert_eq!(state.form, None);
}

#[test]
fn open_recent_lists_the_files_and_opens_the_chosen_one() {
    let mut state = AppState::new();
    state.recent = vec![p("/w/b.acas"), p("/w/a.acas")];
    assert!(run(&mut state, "session.open_recent").is_empty());
    let form = state.form.as_ref().expect("the recent form");
    assert_eq!(form.command.as_str(), "session.open_recent");
    let field = &form.fields[0];
    assert_eq!(
        (field.name.as_str(), field.label.as_str()),
        ("file", "File")
    );
    assert_eq!(field.text, p("/w/b.acas").display().to_string());
    let letters: Vec<char> = choices(field).iter().map(|&(_, letter)| letter).collect();
    assert_eq!(letters, ['1', '2']);
    // The single-field recent form is submitted by the option letter itself.
    assert_eq!(
        act(&mut state, Action::FormEdit(0, "2".to_string())),
        [Effect::ReadFile(p("/w/a.acas"))]
    );
    assert_eq!(state.form, None);
}

#[test]
fn open_recent_with_changes_asks_first_then_lists() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "session.open_recent");
    assert_unsaved_form(&state, "session.open_recent");
    answer(&mut state, "Discard");
    let form = state.form.as_ref().expect("the recent form follows");
    assert_eq!(form.fields[0].name, "file");
}

#[test]
fn a_missing_recent_file_is_dropped_from_the_list() {
    let mut state = AppState::new();
    state.recent = vec![p("/w/b.acas"), p("/w/a.acas")];
    let effects = act(
        &mut state,
        Action::FileFailed(FilePurpose::Open, p("/w/b.acas"), "not found".into()),
    );
    assert_eq!(effects, [Effect::SaveRecent(vec![p("/w/a.acas")])]);
    assert_eq!(state.recent, [p("/w/a.acas")]);
    assert_eq!(status(&state), "Open: not found");
}

#[test]
fn opening_moves_the_file_to_the_front() {
    let mut state = AppState::new();
    state.recent = vec![p("/w/b.acas"), p("/w/a.acas")];
    let effects = act(
        &mut state,
        Action::FileRead(p("/w/a.acas"), file_text(&["a"])),
    );
    assert_eq!(
        effects,
        [Effect::SaveRecent(vec![p("/w/a.acas"), p("/w/b.acas")])]
    );
}

#[test]
fn a_file_with_an_unusable_plot_view_opens_with_the_default_view() {
    // The entries load, the view is reset, and the status line says so.
    let mut s = Session::new();
    s.append(
        parse("x^2", &s.parse_context()).expect("parses"),
        None,
        Provenance::Authored,
    );
    s.set_plot_view(acas_session::PlotView {
        x: (1e16, 1e16 + 2.0),
        ..Default::default()
    });
    let mut state = AppState::new();
    act(
        &mut state,
        Action::FileRead(p("/w/v.acas"), s.to_json().expect("serializes")),
    );
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(
        *state.session.plot_view(),
        acas_session::PlotView::default()
    );
    assert_eq!(status(&state), "Opened v.acas (plot view reset)");
}

// ---------------------------------------------------------------- one dialog at a time

fn is_choose(effects: &[Effect]) -> bool {
    matches!(effects, [Effect::ChooseFile(_)])
}

#[test]
fn a_second_dialog_is_refused_while_one_is_open() {
    let mut state = saved_state();
    assert!(is_choose(&run(&mut state, "export.latex")));
    for id in ["export.latex", "session.save_as"] {
        assert_eq!(run(&mut state, id), [], "{id}");
        assert_eq!(status(&state), "A file dialog is already open", "{id}");
    }
    // Once the dialog answers, another may open.
    act(
        &mut state,
        Action::FileChosen(FilePurpose::ExportLatex, None),
    );
    assert!(is_choose(&run(&mut state, "session.save_as")));
}

#[test]
fn open_is_refused_while_a_dialog_is_open() {
    let mut state = saved_state();
    assert!(is_choose(&run(&mut state, "session.save_as")));
    assert_eq!(run(&mut state, "session.open"), []);
    assert_eq!(status(&state), "A file dialog is already open");
}

#[test]
fn save_in_the_unsaved_form_is_refused_while_a_dialog_is_open_and_never_quits_later() {
    // An export dialog is open, then Quit ▸ Save needs a dialog of its own, so that save is
    // refused and leaves no continuation behind.
    let mut state = AppState::new();
    author(&mut state, "x^2");
    assert!(is_choose(&run(&mut state, "export.latex")));
    run(&mut state, "app.quit");
    assert_unsaved_form(&state, "app.quit");
    assert_eq!(answer(&mut state, "Save"), []);
    assert_eq!(status(&state), "A file dialog is already open");
    // The export finishes with a path.
    let effects = act(
        &mut state,
        Action::FileChosen(FilePurpose::ExportLatex, Some(p("/w/e.tex"))),
    );
    let [Effect::WriteFile { path, .. }] = effects.as_slice() else {
        panic!("expected the export's write: {effects:?}");
    };
    act(
        &mut state,
        Action::FileWritten(FilePurpose::ExportLatex, path.clone()),
    );
    // A later, unrelated save does not quit.
    run(&mut state, "session.save_as");
    let effects = act(
        &mut state,
        Action::FileChosen(FilePurpose::Save, Some(p("/w/b.acas"))),
    );
    let [Effect::WriteFile { path, .. }] = effects.as_slice() else {
        panic!("expected the save's write: {effects:?}");
    };
    let effects = act(
        &mut state,
        Action::FileWritten(FilePurpose::Save, path.clone()),
    );
    assert!(!effects.contains(&Effect::Quit), "{effects:?}");
}

// ---------------------------------------------------------------- unreadable parts

const RESERVED: &str = "trace(v) := v^2";
const RESERVED_LINE: &str = "trace(v) := v^2  this name is reserved";

/// The JSON of a session file whose typed entries hold `texts`, readable or not.
fn raw_file(texts: &[&str]) -> Value {
    let mut s = Session::new();
    for _ in texts {
        s.append(sym("q"), None, Provenance::Authored);
    }
    let mut v: Value = serde_json::from_str(&s.to_json().expect("serializes")).expect("JSON");
    for (index, text) in texts.iter().enumerate() {
        v["entries"][index]["text"] = json!(text);
    }
    v
}

/// Makes entry `index` of `file` a command's result with an argument that does not parse.
fn break_origin(file: &mut Value, index: usize) {
    let settings = file["settings"].clone();
    file["entries"][index]["provenance"] = json!({
        "type": "command",
        "command": "calculus.lim",
        "inputs": [1],
        "selection": null,
        "args": { "point": { "expr": "1 +" } },
        "settings": settings,
    });
}

/// Gives `file` a plot of `curves`.
fn set_curves(file: &mut Value, curves: &[&str]) {
    let curves: Vec<Value> = curves.iter().map(|expr| json!({ "expr": expr })).collect();
    file["plots"] = json!([{
        "curves": curves,
        "view": { "x": [-5.0, 5.0], "y": [-5.0, 5.0], "lock_aspect": false, "grid": true },
        "pane": "beside",
    }]);
}

/// Reads `file` as `/w/c.acas`.
fn open_file(state: &mut AppState, file: &Value) -> Vec<Effect> {
    act(state, Action::FileRead(p("/w/c.acas"), file.to_string()))
}

/// Answers the question with the option `letter`, as a key press does.
fn choose_answer(state: &mut AppState, letter: char) -> Vec<Effect> {
    pick(state, "unreadable", &letter.to_string())
}

/// The lines the open form shows above its fields.
fn notes(state: &AppState) -> &[String] {
    &state.form.as_ref().expect("a form is open").notes
}

/// A saved session, `/w/a.acas`, that was asked to open a file whose second entry is unreadable.
fn asked() -> AppState {
    let mut state = saved_state();
    open_file(&mut state, &raw_file(&["a", RESERVED]));
    assert_eq!(state.mode, Mode::Form);
    assert_eq!(notes(&state).len(), 2);
    state
}

/// The session of [`saved_state`], untouched.
fn assert_untouched(state: &AppState) {
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.file, Some(p("/w/a.acas")));
    assert!(!state.dirty());
    assert_eq!(state.recent, [p("/w/a.acas")]);
}

/// No question is left to answer.
fn assert_nothing_pending(state: &AppState) {
    assert_eq!(state.form, None);
    assert_ne!(state.mode, Mode::Form);
}

fn mcp(state: &mut AppState, kind: McpRequestKind) -> Vec<Effect> {
    // The receiver is not read: these tests look at the state.
    let (tx, _rx) = channel();
    let request = McpRequest {
        kind,
        reply: ReplyTx(Arc::new(tx)),
    };
    act(state, Action::Mcp(request))
}

#[test]
fn an_unreadable_entry_asks_before_anything_changes() {
    let mut state = saved_state();
    let effects = open_file(&mut state, &raw_file(&["a", RESERVED]));
    assert!(effects.is_empty(), "{effects:?}");
    assert_untouched(&state);
    assert_eq!(state.mode, Mode::Form);
    let form = state.form.as_ref().expect("the question");
    assert_eq!(form.command.as_str(), "session.open");
    assert_eq!(
        form.notes,
        [
            "Open c.acas: 1 entry could not be read".to_string(),
            format!("#2  {RESERVED_LINE}"),
        ]
    );
    assert_eq!(form.fields.len(), 1);
    let field = &form.fields[0];
    assert_eq!(
        (
            field.name.as_str(),
            field.label.as_str(),
            field.text.as_str()
        ),
        ("unreadable", "Unreadable entries", "Keep as comments")
    );
    assert_eq!(
        choices(field),
        [("Keep as comments", 'k'), ("Ignore", 'i'), ("Cancel", 'c')]
    );
}

#[test]
fn keep_opens_the_file_with_comments_and_unsaved() {
    let mut state = asked();
    let effects = choose_answer(&mut state, 'k');
    assert_eq!(
        effects,
        [Effect::SaveRecent(vec![p("/w/c.acas"), p("/w/a.acas")])]
    );
    assert_eq!(state.session.entries().len(), 2);
    assert!(matches!(state.session.entries()[1].body, Body::Comment(_)));
    assert_eq!(state.file, Some(p("/w/c.acas")));
    assert!(state.dirty(), "the file on disk is not what is shown");
    assert_eq!(state.title(), "AkinoCAS — c.acas *");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.form, None);
    assert_eq!(status(&state), "Opened c.acas (1 entry kept as comments)");
}

#[test]
fn ignore_opens_the_file_without_the_entry_and_unsaved() {
    let mut state = asked();
    let effects = choose_answer(&mut state, 'i');
    assert_eq!(
        effects,
        [Effect::SaveRecent(vec![p("/w/c.acas"), p("/w/a.acas")])]
    );
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.file, Some(p("/w/c.acas")));
    assert!(state.dirty());
    assert_eq!(status(&state), "Opened c.acas (1 entry ignored)");
    assert_nothing_pending(&state);
}

#[test]
fn the_message_counts_the_entries() {
    for (letter, message, left) in [
        ('k', "Opened c.acas (2 entries kept as comments)", 3),
        ('i', "Opened c.acas (2 entries ignored)", 1),
    ] {
        let mut state = AppState::new();
        open_file(&mut state, &raw_file(&["a", RESERVED, RESERVED]));
        assert_eq!(notes(&state)[0], "Open c.acas: 2 entries could not be read");
        choose_answer(&mut state, letter);
        assert_eq!(status(&state), message);
        assert_eq!(state.session.entries().len(), left, "{letter}");
    }
}

#[test]
fn enter_keeps_as_comments() {
    let mut state = asked();
    run(&mut state, "form.submit");
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(status(&state), "Opened c.acas (1 entry kept as comments)");
}

#[test]
fn cancel_and_escape_change_nothing() {
    let mut state = asked();
    assert!(choose_answer(&mut state, 'c').is_empty());
    assert_untouched(&state);
    assert_nothing_pending(&state);

    let mut state = asked();
    assert!(run(&mut state, "form.cancel").is_empty());
    assert_untouched(&state);
    assert_nothing_pending(&state);
}

#[test]
fn a_recovered_session_stays_unsaved_until_it_is_saved() {
    for letter in ['k', 'i'] {
        let mut state = asked();
        choose_answer(&mut state, letter);
        // An edit must not make the session look saved.
        author(&mut state, "y");
        assert!(state.dirty(), "{letter}");
        run(&mut state, "session.new");
        assert_unsaved_form(&state, "session.new");
        answer(&mut state, "Cancel");

        run(&mut state, "session.save");
        act(
            &mut state,
            Action::FileWritten(FilePurpose::Save, p("/w/c.acas")),
        );
        assert!(!state.dirty(), "{letter}");
        run(&mut state, "session.new");
        assert_nothing_pending(&state);
        assert!(state.session.entries().is_empty(), "{letter}");
    }
}

#[test]
fn the_question_lists_five_parts_and_counts_the_rest() {
    let listed = |count: usize| {
        let mut state = AppState::new();
        open_file(&mut state, &raw_file(&vec![RESERVED; count]));
        notes(&state).to_vec()
    };
    let expected = |count: usize, more: Option<&str>| {
        let mut lines = vec![format!("Open c.acas: {count} entries could not be read")];
        lines.extend((1..=5).map(|n| format!("#{n}  {RESERVED_LINE}")));
        lines.extend(more.map(str::to_string));
        lines
    };
    assert_eq!(listed(5), expected(5, None));
    assert_eq!(listed(6), expected(6, Some("and 1 more")));
    assert_eq!(listed(8), expected(8, Some("and 3 more")));
}

#[test]
fn a_listed_text_is_one_short_line() {
    let long = format!("{} +", "abcdefghij".repeat(5));
    let mut state = AppState::new();
    open_file(&mut state, &raw_file(&[&long, "x +\ny +"]));
    let cut = "abcdefghij".repeat(4);
    assert_eq!(
        notes(&state)[1..],
        [
            format!("#1  {cut}…  unexpected end of input"),
            "#2  x + y +  unexpected end of input".to_string(),
        ]
    );
}

#[test]
fn each_kind_of_part_is_named() {
    let mut file = raw_file(&[RESERVED, "a"]);
    break_origin(&mut file, 1);
    set_curves(&mut file, &["x", "x +"]);
    for (letter, message) in [
        (
            'k',
            "Opened c.acas (1 entry kept as comments, 1 curve left out, 1 entry kept as typed)",
        ),
        (
            'i',
            "Opened c.acas (1 entry ignored, 1 curve left out, 1 entry kept as typed)",
        ),
    ] {
        let mut state = AppState::new();
        open_file(&mut state, &file);
        assert_eq!(
            notes(&state),
            [
                "Open c.acas: 1 entry, 1 curve and 1 command option could not be read".to_string(),
                format!("#1  {RESERVED_LINE}"),
                "#2 (how it was made)  1 +  unexpected end of input".to_string(),
                "curve 2  x +  unexpected end of input".to_string(),
            ]
        );
        choose_answer(&mut state, letter);
        assert_eq!(status(&state), message);
        assert_eq!(state.session.curves().len(), 1);
        let last = state.session.entries().last().expect("the second entry");
        assert_eq!(last.provenance, Provenance::Authored);
    }
}

#[test]
fn a_file_with_no_unreadable_entry_is_asked_about_as_parts() {
    let mut curves = raw_file(&["a"]);
    set_curves(&mut curves, &["x +", "t +"]);
    let mut origins = raw_file(&["a", "b"]);
    break_origin(&mut origins, 0);
    break_origin(&mut origins, 1);
    for (file, heading, message) in [
        (
            curves,
            "Open c.acas: 2 curves could not be read",
            "Opened c.acas (2 curves left out)",
        ),
        (
            origins,
            "Open c.acas: 2 command options could not be read",
            "Opened c.acas (2 entries kept as typed)",
        ),
    ] {
        for letter in ['k', 'i'] {
            let mut state = AppState::new();
            open_file(&mut state, &file);
            assert_eq!(notes(&state)[0], heading);
            let form = state.form.as_ref().expect("the question");
            assert_eq!(form.fields[0].label, "Unreadable parts");
            choose_answer(&mut state, letter);
            assert_eq!(status(&state), message);
            assert!(state.dirty());
        }
    }
}

#[test]
fn a_plot_view_reset_is_said_with_the_count() {
    let mut file = raw_file(&["a", RESERVED]);
    set_curves(&mut file, &["x +"]);
    file["plots"][0]["view"]["x"] = json!([1e16, 1e16 + 2.0]);
    let mut state = AppState::new();
    open_file(&mut state, &file);
    choose_answer(&mut state, 'k');
    assert_eq!(
        status(&state),
        "Opened c.acas (1 entry kept as comments, 1 curve left out, plot view reset)"
    );
    assert_eq!(
        *state.session.plot_view(),
        acas_session::PlotView::default()
    );
    assert!(state.dirty());
}

#[test]
fn a_file_refused_for_another_reason_says_why_at_once() {
    let mut file = raw_file(&[RESERVED, "a"]);
    file["entries"][1]["id"] = json!(1);
    let expected = Session::from_json(&file.to_string()).expect_err("refused");
    let mut state = saved_state();
    assert!(open_file(&mut state, &file).is_empty());
    assert_eq!(status(&state), format!("Open: {expected}"));
    assert_untouched(&state);
    assert_nothing_pending(&state);
}

#[test]
fn another_read_replaces_the_question() {
    // A good file opens.
    let mut state = asked();
    open_file(&mut state, &raw_file(&["a", "b", "c"]));
    assert_eq!(state.session.entries().len(), 3);
    assert!(!state.dirty());
    assert_nothing_pending(&state);

    // A refused one leaves no question behind.
    let mut state = asked();
    act(
        &mut state,
        Action::FileRead(p("/w/d.acas"), "not json".into()),
    );
    assert!(status(&state).starts_with("Open: "), "{}", status(&state));
    assert_untouched(&state);
    assert_nothing_pending(&state);

    // Another with unreadable parts is the one the answer opens.
    let mut state = asked();
    open_file(&mut state, &raw_file(&["a", "b", RESERVED]));
    assert_eq!(notes(&state)[1], format!("#3  {RESERVED_LINE}"));
    choose_answer(&mut state, 'i');
    assert_eq!(state.session.entries().len(), 2);
    assert_nothing_pending(&state);
}

#[test]
fn an_mcp_reset_or_open_drops_the_question() {
    let mut state = asked();
    mcp(&mut state, McpRequestKind::Reset);
    assert!(state.session.entries().is_empty());
    assert_eq!(state.mode, Mode::Home);
    assert_nothing_pending(&state);

    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = dir.path().join("m.acas");
    std::fs::write(&path, file_text(&["m", "n"])).expect("writes");
    let mut state = asked();
    mcp(
        &mut state,
        McpRequestKind::Open {
            path: path.display().to_string(),
        },
    );
    assert_eq!(state.session.entries().len(), 2);
    assert_nothing_pending(&state);
}

#[test]
fn an_mcp_reset_leaves_no_form_mode_behind_the_unsaved_form() {
    let mut state = saved_state();
    author(&mut state, "y");
    run(&mut state, "session.new");
    mcp(&mut state, McpRequestKind::Reset);
    assert_eq!(state.mode, Mode::Home);
    assert_nothing_pending(&state);
}

#[test]
fn a_demo_drops_the_question() {
    let mut state = asked();
    act(&mut state, Action::DemoStart("algebra".to_string()));
    assert_eq!(state.mode, Mode::Demo);
    assert_eq!(state.form, None);
    assert_eq!(state.file, Some(p("/w/a.acas")));
    run(&mut state, "demo.escape");
    assert_eq!(state.mode, Mode::Home);
}

/// Starts an MCP simplify, whose result is appended as an entry unless `transient`.
fn start_job(state: &mut AppState, transient: bool) -> JobId {
    let effects = mcp(
        state,
        McpRequestKind::RunOp {
            expr: "x + x".to_string(),
            op: McpOp::Simplify {
                options: SimplifyOptions::default(),
            },
            command: "simplify".to_string(),
            time_limit_ms: 5000,
            order: None,
            transient,
        },
    );
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("expected a job: {effects:?}");
    };
    *job
}

fn finish_job(state: &mut AppState, job: JobId) {
    let output = EngineOutput {
        results: vec![sym("x")],
        note: None,
        warning: None,
    };
    act(state, Action::EngineDone(job, Ok(output)));
}

/// The answer changed nothing: the session of [`saved_state`] with the one new entry.
fn assert_refused_as_changed(state: &AppState) {
    assert_eq!(
        status(state),
        "Open: the session has changed; open the file again"
    );
    assert_nothing_pending(state);
    assert_eq!(state.session.entries().len(), 2);
    assert_eq!(state.file, Some(p("/w/a.acas")));
    assert!(state.dirty());
}

#[test]
fn an_answer_after_an_mcp_edit_is_refused() {
    for letter in ['k', 'i'] {
        let mut state = asked();
        mcp(
            &mut state,
            McpRequestKind::Append {
                text: "y + 1".to_string(),
            },
        );
        assert!(choose_answer(&mut state, letter).is_empty(), "{letter}");
        assert_refused_as_changed(&state);
    }
}

#[test]
fn an_answer_after_a_job_added_its_result_is_refused() {
    let mut state = asked();
    let job = start_job(&mut state, false);
    finish_job(&mut state, job);
    choose_answer(&mut state, 'k');
    assert_refused_as_changed(&state);
}

#[test]
fn cancel_works_after_the_session_changed() {
    let mut state = asked();
    let job = start_job(&mut state, false);
    finish_job(&mut state, job);
    choose_answer(&mut state, 'c');
    assert_nothing_pending(&state);
    assert!(
        !status(&state).contains("has changed"),
        "{}",
        status(&state)
    );
}

#[test]
fn a_refused_demo_keeps_the_question() {
    let mut state = asked();
    let job = start_job(&mut state, true);
    act(&mut state, Action::DemoStart("algebra".to_string()));
    assert_eq!(state.mode, Mode::Form);
    finish_job(&mut state, job);
    choose_answer(&mut state, 'k');
    assert_eq!(state.file, Some(p("/w/c.acas")));
}

#[test]
fn the_question_waits_for_a_running_job() {
    let mut state = asked();
    let job = start_job(&mut state, true);
    for letter in ['k', 'i'] {
        assert!(choose_answer(&mut state, letter).is_empty(), "{letter}");
        assert!(status(&state).contains("Esc cancels"), "{}", status(&state));
        assert_eq!(state.file, Some(p("/w/a.acas")));
        assert_eq!(state.mode, Mode::Form);
    }
    finish_job(&mut state, job);
    choose_answer(&mut state, 'k');
    assert_eq!(state.file, Some(p("/w/c.acas")));
    assert_eq!(state.session.entries().len(), 2);

    // Cancel does not wait.
    let mut state = saved_state();
    author(&mut state, "x + x");
    make_busy(&mut state);
    open_file(&mut state, &raw_file(&[RESERVED]));
    choose_answer(&mut state, 'c');
    assert_nothing_pending(&state);
}
