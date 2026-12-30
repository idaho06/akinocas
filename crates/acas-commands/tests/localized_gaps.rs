//! The Spanish window's remaining messages: a refused comment edit, the reasons listed for a
//! file's unreadable parts, and the engine's warnings and errors, which an MCP client still
//! reads in English.

use std::sync::{Arc, mpsc::channel};

use acas_commands::{
    Action, AppState, CommandId, Effect, Lang, McpOp, McpReply, McpRequest, McpRequestKind, Mode,
    Registry, ReplyTx, localize, update,
};
use acas_engine::{EngineError, EngineOutput, EngineResponse, SimplifyOptions};
use acas_expr::build::{int, sym};
use acas_expr::error::ParseErrorKind;
use acas_i18n::Text;
use acas_session::{EntryId, Provenance, Session};

const PERIODIC: &str = "periodic equation: only its principal solutions are listed";

fn spanish() -> (AppState, Registry) {
    let mut state = AppState::new();
    state.system_lang = Lang::Es;
    (state, Registry::builtin().localized(Lang::Es))
}

#[test]
fn a_comment_edit_whose_entry_is_gone_says_so_in_spanish() {
    let (mut state, registry) = spanish();
    state.mode = Mode::Author;
    state.editing = Some(EntryId(99));
    state.author = "\"hola".to_owned();
    update(
        &mut state,
        &registry,
        Action::Run(CommandId::new("author.accept")),
    );
    assert_eq!(
        state.status_text(&registry),
        "Editar comentario: esa entrada ya no existe"
    );
}

#[test]
fn the_reason_for_an_unreadable_entry_is_spanish() {
    let (mut state, registry) = spanish();
    let mut session = Session::new();
    session.append(sym("q"), None, Provenance::Authored);
    let file = session
        .to_json()
        .expect("serializes")
        .replace("\"q\"", "\"1 +\"");
    update(
        &mut state,
        &registry,
        Action::FileRead("/w/c.acas".into(), file),
    );
    let note = &state.form.as_ref().expect("the question").notes[1];
    let reason = localize::parse_kind(Lang::Es, &ParseErrorKind::UnexpectedEnd);
    assert!(note.ends_with(&reason), "{note}");
}

/// The status line and the MCP reply once a Spanish window's `simplify` job answers `response`.
fn answered(response: EngineResponse) -> (String, McpReply) {
    let (mut state, registry) = spanish();
    let (tx, rx) = channel();
    let request = McpRequest {
        kind: McpRequestKind::RunOp {
            expr: "x".to_owned(),
            op: McpOp::Simplify {
                options: SimplifyOptions::default(),
            },
            command: "simplify".to_owned(),
            time_limit_ms: 5000,
            order: None,
            transient: false,
        },
        reply: ReplyTx(Arc::new(tx)),
    };
    let effects = update(&mut state, &registry, Action::Mcp(request));
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    update(&mut state, &registry, Action::EngineDone(*job, response));
    let reply = rx.recv().expect("a reply");
    (state.status_text(&registry), reply)
}

#[test]
fn an_engine_warning_is_spanish_on_screen_and_english_over_mcp() {
    let (status, reply) = answered(Ok(EngineOutput {
        results: vec![int(1)],
        note: None,
        warning: Some(Text::new("msg-engine-periodic", PERIODIC)),
    }));
    assert!(status.contains("ecuación periódica"), "{status}");
    match reply {
        McpReply::Engine {
            response: Ok(output),
            ..
        } => assert_eq!(output.warning.map(String::from).as_deref(), Some(PERIODIC)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_engine_error_is_spanish_on_screen_and_english_over_mcp() {
    let text = Text::new("msg-engine-periodic", PERIODIC);
    let (status, reply) = answered(Err(EngineError::Unsupported(text)));
    assert!(status.contains("ecuación periódica"), "{status}");
    let reply = format!("{reply:?}");
    assert!(!reply.contains("ecuación"), "{reply}");
}
