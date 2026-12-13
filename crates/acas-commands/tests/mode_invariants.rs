//! The mode invariants: entering Plot mode drops the selection, and replacing the session (Open,
//! the MCP open) closes every overlay and forgets the modes they would return to.

use std::sync::{Arc, mpsc::channel};

use acas_commands::{
    Action, AppState, CommandId, McpReply, McpRequest, McpRequestKind, Mode, Registry, ReplyTx,
    update,
};
use acas_expr::parser::{ParseContext, parse};
use acas_session::{Provenance, Session};

fn act(state: &mut AppState, action: Action) {
    update(state, &Registry::builtin(), action);
}

fn run(state: &mut AppState, id: &str) {
    act(state, Action::Run(CommandId::new(id)));
}

/// A state holding `(a+b)^2 + c`, highlighted.
fn with_entry() -> AppState {
    let mut state = AppState::new();
    let expr = parse("(a+b)^2 + c", &ParseContext::default()).expect("parses");
    let id = state
        .session
        .append(expr, Some("(a+b)^2 + c".into()), Provenance::Authored);
    state.highlight = Some(id);
    state
}

fn file_text() -> String {
    let mut session = Session::new();
    let expr = parse("y", &session.parse_context()).expect("parses");
    session.append(expr, None, Provenance::Authored);
    session.to_json().expect("serializes")
}

// ---------------------------------------------------------------- the plot click

#[test]
fn a_plot_click_from_select_drops_the_selection() {
    let mut state = with_entry();
    run(&mut state, "select.start");
    assert_eq!(state.mode, Mode::Select);
    assert!(state.selection.is_some());
    act(&mut state, Action::PlotSetCross { x: 1.0, y: 2.0 });
    assert_eq!(state.mode, Mode::Plot);
    assert_eq!(state.selection, None);
    run(&mut state, "plot.exit");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.selection, None);
}

// ---------------------------------------------------------------- replacing the session

/// Opens `overlay` (a command id), then the menu bar over it, as a click on the bar does.
fn overlay_with_menu(overlay: &str) -> AppState {
    let mut state = with_entry();
    run(&mut state, overlay);
    act(&mut state, Action::OpenMenu);
    assert_eq!(state.mode, Mode::Menu);
    state
}

/// The state is Home, with no overlay left, and the next menu open and close ends in Home.
#[track_caller]
fn assert_clean_home(state: &mut AppState) {
    assert_eq!(state.mode, Mode::Home);
    assert!(state.form.is_none(), "the form is closed");
    assert!(state.palette.is_none(), "the palette is closed");
    assert!(state.help.is_none(), "help is closed");
    assert_eq!(state.selection, None);
    assert_eq!(state.return_mode, Mode::Home);
    act(state, Action::OpenMenu);
    run(state, "menu.close");
    assert_eq!(state.mode, Mode::Home);
    assert_eq!(state.return_mode, Mode::Home);
}

const OVERLAYS: [&str; 3] = ["algebra.simplify", "palette.open", "help.context"];

#[test]
fn open_closes_every_overlay() {
    for overlay in OVERLAYS {
        let mut state = overlay_with_menu(overlay);
        act(
            &mut state,
            Action::FileRead("/w/c.acas".into(), file_text()),
        );
        assert_clean_home(&mut state);
    }
}

#[test]
fn the_mcp_open_closes_every_overlay() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("o.acas");
    std::fs::write(&path, file_text()).expect("written");
    for overlay in OVERLAYS {
        let mut state = overlay_with_menu(overlay);
        let (tx, rx) = channel();
        let request = McpRequest {
            kind: McpRequestKind::Open {
                path: path.to_str().expect("utf-8").to_owned(),
            },
            reply: ReplyTx(Arc::new(tx)),
        };
        act(&mut state, Action::Mcp(request));
        match rx.recv().expect("a reply") {
            McpReply::Text(result) => assert!(result.is_ok(), "{result:?}"),
            other => panic!("expected a text reply, got {other:?}"),
        }
        assert_clean_home(&mut state);
    }
}
