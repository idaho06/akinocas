//! Export view (File ▸ Export view as PNG…): asks for a file and asks the app to write a PNG
//! screenshot of the window's view.

use std::path::PathBuf;

use acas_commands::{
    Action, AppState, CommandId, Effect, FilePurpose, FileRequest, Registry, update,
};

fn act(state: &mut AppState, action: Action) -> Vec<Effect> {
    update(state, &Registry::builtin(), action)
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    act(state, Action::Run(CommandId::new(id)))
}

fn p(path: &str) -> PathBuf {
    PathBuf::from(path)
}

fn status(state: &AppState) -> String {
    state.status_text(&Registry::builtin())
}

#[test]
fn export_view_is_available_and_asks_for_a_file() {
    assert!(Registry::builtin().is_available("export.view"));
    let mut state = AppState::new();
    assert_eq!(
        run(&mut state, "export.view"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::ExportView,
            suggested: None
        })]
    );
}

#[test]
fn the_suggestion_is_the_sessions_file_as_png() {
    let mut state = AppState::new();
    state.file = Some(p("/w/a.acas"));
    assert_eq!(
        run(&mut state, "export.view"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::ExportView,
            suggested: Some(p("/w/a.png"))
        })]
    );
}

#[test]
fn a_chosen_path_gets_the_png_extension_and_the_export_effect() {
    let mut state = AppState::new();
    for (given, want) in [("/w/v", "/w/v.png"), ("/w/v.PNG", "/w/v.PNG")] {
        assert_eq!(
            act(
                &mut state,
                Action::FileChosen(FilePurpose::ExportView, Some(p(given)))
            ),
            [Effect::ExportView { path: p(want) }],
            "{given}"
        );
    }
}

#[test]
fn another_extension_is_refused() {
    let mut state = AppState::new();
    assert!(
        act(
            &mut state,
            Action::FileChosen(FilePurpose::ExportView, Some(p("/w/v.svg")))
        )
        .is_empty()
    );
    assert_eq!(status(&state), "Export view: use .png");
}

#[test]
fn a_finished_export_says_so_and_a_failed_one_why() {
    let mut state = AppState::new();
    act(
        &mut state,
        Action::FileWritten(FilePurpose::ExportView, p("/w/v.png")),
    );
    assert_eq!(status(&state), "Exported v.png");
    act(
        &mut state,
        Action::FileFailed(
            FilePurpose::ExportView,
            p("/w/v.png"),
            "disk full".to_owned(),
        ),
    );
    assert_eq!(status(&state), "Export view: disk full");
}
