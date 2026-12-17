//! The session precision mode and digits on the way to the engine: the engine settings
//! conversion, the digits resolution (an explicit argument, then the session value, then the
//! surface's own default: the window's preference or the MCP's 10), the Approximate form's
//! starting value, and the MCP `set_setting` / `settings` requests for the two settings.

use std::sync::{Arc, mpsc::Receiver, mpsc::channel};

use acas_commands::{
    Action, AppState, CommandId, Effect, McpOp, McpReply, McpRequest, McpRequestKind, Mode,
    Registry, ReplyTx, eval_settings, update,
};
use acas_engine::{EngineError, EngineOp, EngineRequest, Precision as EnginePrecision};
use acas_session::{Precision, Provenance, SessionSettings};

fn session_with(precision: Precision, digits: Option<u32>) -> SessionSettings {
    SessionSettings {
        precision,
        digits,
        ..SessionSettings::default()
    }
}

// ---- the engine's view ----

#[test]
fn the_default_session_settings_convert_with_the_surface_digits() {
    for default_digits in [6, 10] {
        let settings = eval_settings(&SessionSettings::default(), default_digits).expect("ok");
        assert_eq!(settings.precision, EnginePrecision::Exact);
        assert_eq!(settings.precision_digits, default_digits);
    }
}

#[test]
fn the_precision_and_the_session_digits_convert() {
    for (precision, expected) in [
        (Precision::Exact, EnginePrecision::Exact),
        (Precision::Mixed, EnginePrecision::Mixed),
        (Precision::Approximate, EnginePrecision::Approximate),
    ] {
        let settings = eval_settings(&session_with(precision, Some(33)), 6).expect("ok");
        assert_eq!(settings.precision, expected);
        assert_eq!(settings.precision_digits, 33, "the session value wins");
    }
}

// ---- the window ----

fn with_entry(text: &str) -> AppState {
    let mut state = AppState::new();
    let expr = acas_expr::parser::parse(text, &state.session.parse_context()).expect("parses");
    let id = state
        .session
        .append(expr, Some(text.to_string()), Provenance::Authored);
    state.highlight = Some(id);
    state
}

/// Runs the command `id` on the highlighted entry, submitting its form with the defaults.
fn start(state: &mut AppState, id: &str) -> EngineRequest {
    let registry = Registry::builtin();
    let mut effects = update(state, &registry, Action::Run(CommandId::new(id)));
    if state.mode == Mode::Form {
        effects = update(state, &registry, Action::Run(CommandId::new("form.submit")));
    }
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(_, request)]) => request,
        other => panic!("expected one engine job: {other:?}"),
    }
}

#[test]
fn a_window_command_sends_the_session_precision_and_digits() {
    let mut state = with_entry("x");
    state
        .session
        .set_settings(session_with(Precision::Mixed, Some(12)));
    let request = start(&mut state, "algebra.simplify");
    assert_eq!(request.settings.precision, EnginePrecision::Mixed);
    assert_eq!(request.settings.precision_digits, 12);
}

#[test]
fn without_session_digits_the_window_uses_its_preference() {
    let mut state = with_entry("x");
    state
        .session
        .set_settings(session_with(Precision::Approximate, None));
    assert_eq!(
        start(&mut state, "algebra.simplify")
            .settings
            .precision_digits,
        6
    );
    let mut state = with_entry("x");
    state.prefs.approximate_digits = 9;
    state
        .session
        .set_settings(session_with(Precision::Approximate, None));
    assert_eq!(
        start(&mut state, "algebra.simplify")
            .settings
            .precision_digits,
        9
    );
}

#[test]
fn the_approximate_form_starts_at_the_session_digits() {
    let digits_of = |prefs: i64, session: Option<u32>| {
        let mut state = with_entry("1/3");
        state.prefs.approximate_digits = prefs;
        state
            .session
            .set_settings(session_with(Precision::Exact, session));
        match start(&mut state, "algebra.approximate").op {
            EngineOp::Approximate { digits, .. } => digits,
            other => panic!("not an Approximate: {other:?}"),
        }
    };
    assert_eq!(digits_of(6, None), 6, "the preference when nothing is set");
    assert_eq!(digits_of(9, None), 9);
    assert_eq!(
        digits_of(9, Some(12)),
        12,
        "the session value over the preference"
    );
}

// ---- the MCP ----

fn request(kind: McpRequestKind) -> (McpRequest, Receiver<McpReply>) {
    let (tx, rx) = channel();
    (
        McpRequest {
            kind,
            reply: ReplyTx(Arc::new(tx)),
        },
        rx,
    )
}

fn text_reply(rx: &Receiver<McpReply>) -> Result<String, String> {
    match rx.recv().expect("a reply") {
        McpReply::Text(result) => result,
        other => panic!("expected a text reply, got {other:?}"),
    }
}

fn set(state: &mut AppState, name: &str, value: &str) -> Result<String, String> {
    let (req, rx) = request(McpRequestKind::SetSetting {
        name: name.to_owned(),
        value: value.to_owned(),
    });
    update(state, &Registry::builtin(), Action::Mcp(req));
    text_reply(&rx)
}

fn settings(state: &mut AppState) -> String {
    let (req, rx) = request(McpRequestKind::Settings);
    update(state, &Registry::builtin(), Action::Mcp(req));
    text_reply(&rx).expect("settings")
}

/// The engine request of an MCP `op` on `1/3`.
fn run_op(state: &mut AppState, op: McpOp, command: &str) -> EngineRequest {
    let (req, _rx) = request(McpRequestKind::RunOp {
        expr: "1/3".to_owned(),
        op,
        command: command.to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    });
    let effects = update(state, &Registry::builtin(), Action::Mcp(req));
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::RunEngine(job, request)]) => {
            // Answer the job, so the next request is not refused as busy.
            update(
                state,
                &Registry::builtin(),
                Action::EngineDone(job, Err(EngineError::Timeout)),
            );
            request
        }
        other => panic!("expected one engine job: {other:?}"),
    }
}

fn approximate_digits(state: &mut AppState, explicit: Option<u32>) -> u32 {
    match run_op(
        state,
        McpOp::Approximate { digits: explicit },
        "approximate",
    )
    .op
    {
        EngineOp::Approximate { digits, .. } => digits,
        other => panic!("not an Approximate: {other:?}"),
    }
}

#[test]
fn set_setting_precision_and_digits_reply_the_changed_line() {
    let mut state = AppState::new();
    assert_eq!(
        set(&mut state, "precision", "mixed"),
        Ok("precision = mixed".into())
    );
    assert_eq!(set(&mut state, "digits", "12"), Ok("digits = 12".into()));
    assert_eq!(state.session.settings().precision, Precision::Mixed);
    assert_eq!(state.session.settings().digits, Some(12));
    assert_eq!(
        set(&mut state, "digits", "default"),
        Ok("digits = default".into())
    );
    assert_eq!(state.session.settings().digits, None);
    assert_eq!(
        set(&mut state, "precision", "approximate"),
        Ok("precision = approximate".into())
    );
    assert_eq!(
        set(&mut state, "precision", "exact"),
        Ok("precision = exact".into())
    );
}

#[test]
fn set_setting_refuses_bad_values_and_changes_nothing() {
    let mut state = AppState::new();
    let before = state.session.settings().clone();
    let error = set(&mut state, "precision", "loose").expect_err("refused");
    assert!(
        error.contains("unknown value \"loose\" for precision"),
        "{error}"
    );
    assert!(error.contains("exact, mixed, approximate"), "{error}");
    for bad in ["0", "101", "-1", "six", "", "1.5"] {
        let error = set(&mut state, "digits", bad).expect_err(bad);
        assert!(error.contains("digits"), "{bad}: {error}");
        assert!(
            error.contains("1") && error.contains("100"),
            "{bad}: {error}"
        );
    }
    let error = set(&mut state, "nonsense", "1").expect_err("refused");
    assert!(
        error.contains("precision") && error.contains("digits"),
        "{error}"
    );
    assert_eq!(state.session.settings(), &before);
}

#[test]
fn the_digits_edges_are_accepted() {
    let mut state = AppState::new();
    assert_eq!(set(&mut state, "digits", "1"), Ok("digits = 1".into()));
    assert_eq!(set(&mut state, "digits", "100"), Ok("digits = 100".into()));
}

#[test]
fn settings_lists_the_precision_and_the_digits() {
    let mut state = AppState::new();
    let text = settings(&mut state);
    assert!(
        text.contains("precision = exact\ndigits = default\n"),
        "{text}"
    );
    set(&mut state, "precision", "mixed").expect("set");
    set(&mut state, "digits", "20").expect("set");
    let text = settings(&mut state);
    assert!(text.contains("precision = mixed\ndigits = 20\n"), "{text}");
    // The assumptions stay the last line.
    assert!(text.ends_with("assumptions = (none)"), "{text}");
}

#[test]
fn a_setting_change_is_one_undo_step() {
    let mut state = AppState::new();
    set(&mut state, "precision", "approximate").expect("set");
    assert!(state.session.undo());
    assert_eq!(state.session.settings().precision, Precision::Exact);
    // The same value again records no step.
    set(&mut state, "digits", "12").expect("set");
    set(&mut state, "digits", "12").expect("set");
    assert!(state.session.undo());
    assert_eq!(state.session.settings().digits, None);
    assert!(!state.session.undo());
}

#[test]
fn the_mcp_approximate_digits_resolve_argument_then_session_then_ten() {
    let mut state = AppState::new();
    assert_eq!(approximate_digits(&mut state, None), 10, "the MCP default");
    set(&mut state, "digits", "12").expect("set");
    assert_eq!(
        approximate_digits(&mut state, None),
        12,
        "the session value"
    );
    assert_eq!(
        approximate_digits(&mut state, Some(5)),
        5,
        "the argument wins"
    );
}

#[test]
fn an_mcp_operation_sends_the_precision_with_the_mcp_default_digits() {
    let mut state = AppState::new();
    // The window's preference does not apply to an MCP request.
    state.prefs.approximate_digits = 6;
    set(&mut state, "precision", "mixed").expect("set");
    let sent = run_op(
        &mut state,
        McpOp::Simplify {
            options: Default::default(),
        },
        "simplify",
    );
    assert_eq!(sent.settings.precision, EnginePrecision::Mixed);
    assert_eq!(sent.settings.precision_digits, 10);
    set(&mut state, "digits", "7").expect("set");
    let sent = run_op(
        &mut state,
        McpOp::Simplify {
            options: Default::default(),
        },
        "simplify",
    );
    assert_eq!(sent.settings.precision_digits, 7);
}
