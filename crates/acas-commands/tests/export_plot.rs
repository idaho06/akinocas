//! Export plot (File ▸ Export plot as SVG/PNG…): asks for a file, picks the format by its
//! extension and asks the app to write it.

use std::path::PathBuf;

use acas_commands::export::PlotFormat;
use acas_commands::{
    Action, AppState, CommandId, Effect, FilePurpose, FileRequest, Registry, update,
};
use acas_expr::parser::parse;
use acas_session::{Curve, PanePlace};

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

/// A state whose plot has the curve `x^2`, its pane shown Beside.
fn plotted() -> AppState {
    let mut state = AppState::new();
    let expr = parse("x^2", &state.session.parse_context()).unwrap();
    state.session.add_curve(Curve {
        expr,
        source: None,
        range: None,
        discrete: None,
        domain: Vec::new(),
    });
    state.session.set_pane(PanePlace::Beside);
    state
}

fn chosen(state: &mut AppState, path: &str) -> Vec<Effect> {
    act(
        state,
        Action::FileChosen(FilePurpose::ExportPlot, Some(p(path))),
    )
}

#[test]
fn export_plot_is_available_and_asks_for_a_file() {
    assert!(Registry::builtin().is_available("export.plot"));
    let mut state = plotted();
    assert_eq!(
        run(&mut state, "export.plot"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::ExportPlot,
            suggested: None
        })]
    );
}

#[test]
fn the_suggestion_is_the_sessions_file_as_svg() {
    let mut state = plotted();
    state.file = Some(p("/w/a.acas"));
    assert_eq!(
        run(&mut state, "export.plot"),
        [Effect::ChooseFile(FileRequest {
            purpose: FilePurpose::ExportPlot,
            suggested: Some(p("/w/a.svg"))
        })]
    );
}

#[test]
fn an_empty_plot_is_refused() {
    let mut state = AppState::new();
    assert!(run(&mut state, "export.plot").is_empty());
    assert_eq!(status(&state), "Export plot: nothing to export");
}

#[test]
fn the_extension_picks_the_format() {
    for (path, want, format) in [
        ("/w/p.svg", "/w/p.svg", PlotFormat::Svg),
        ("/w/p.SVG", "/w/p.SVG", PlotFormat::Svg),
        ("/w/p", "/w/p.svg", PlotFormat::Svg),
        ("/w/p.png", "/w/p.png", PlotFormat::Png),
        ("/w/p.PNG", "/w/p.PNG", PlotFormat::Png),
    ] {
        let mut state = plotted();
        assert_eq!(
            chosen(&mut state, path),
            [Effect::ExportPlot {
                path: p(want),
                format
            }],
            "{path}"
        );
    }
}

#[test]
fn another_extension_is_refused() {
    let mut state = plotted();
    assert!(chosen(&mut state, "/w/p.jpg").is_empty());
    assert_eq!(status(&state), "Export plot: use .svg or .png");
}

#[test]
fn a_png_needs_the_pane_shown_but_an_svg_does_not() {
    let mut state = plotted();
    state.session.set_pane(PanePlace::Hidden);
    assert!(chosen(&mut state, "/w/p.png").is_empty());
    assert_eq!(status(&state), "Export plot: show the plot pane first");
    assert!(matches!(
        chosen(&mut state, "/w/p.svg").as_slice(),
        [Effect::ExportPlot {
            format: PlotFormat::Svg,
            ..
        }]
    ));
}

#[test]
fn a_finished_export_says_so_and_a_failed_one_why() {
    let mut state = plotted();
    let dirty = state.dirty();
    assert!(
        act(
            &mut state,
            Action::FileWritten(FilePurpose::ExportPlot, p("/w/p.svg"))
        )
        .is_empty()
    );
    assert_eq!(status(&state), "Exported p.svg");
    assert_eq!(state.dirty(), dirty);
    assert_eq!(state.file, None);
    act(
        &mut state,
        Action::FileFailed(FilePurpose::ExportPlot, p("/w/p.png"), "denied".into()),
    );
    assert_eq!(status(&state), "Export plot: denied");
}
