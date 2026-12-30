//! The MCP requests a Spanish window answers: every reply reads as an English window's does.

use std::sync::{Arc, mpsc::channel};

use acas_commands::{
    Action, AppState, Lang, McpRequest, McpRequestKind, Registry, ReplyTx, update,
};
use acas_expr::build::sym;
use acas_session::Provenance;

#[test]
fn replies_from_a_spanish_window_match_the_english_ones() {
    let replies = |lang: Lang| {
        let registry = Registry::builtin().localized(lang);
        let mut state = AppState::new();
        state.system_lang = lang;
        // An entry made by a command, whose origin the steps reply names.
        state.session.append(
            sym("x"),
            None,
            Provenance::Command {
                command: "calculus.diff".to_owned(),
                inputs: Vec::new(),
                selection: None,
                args: Default::default(),
                settings: state.session.settings().clone(),
            },
        );
        let mut ask = |kind| {
            let (tx, rx) = channel();
            let request = McpRequest {
                kind,
                reply: ReplyTx(Arc::new(tx)),
            };
            update(&mut state, &registry, Action::Mcp(request));
            rx.recv().unwrap_or_else(|e| panic!("no reply: {e}"))
        };
        [
            McpRequestKind::Define {
                lhs: "a".to_owned(),
                rhs: "2".to_owned(),
            },
            McpRequestKind::Entries,
            McpRequestKind::Entry { n: 1 },
            McpRequestKind::Steps { n: 1 },
            McpRequestKind::Entry { n: 9 },
            McpRequestKind::Settings,
            McpRequestKind::Undo,
            McpRequestKind::Parse {
                expr: "x +".to_owned(),
            },
            // The loaded comments are inserted as the MCP's language writes them.
            McpRequestKind::Library {
                topic: Some("triangles".to_owned()),
            },
            McpRequestKind::Entries,
        ]
        .map(|kind| format!("{:?}", ask(kind)))
    };
    assert_eq!(replies(Lang::Es), replies(Lang::En));
}
