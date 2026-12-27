//! The error texts of the MCP requests: a parse error names its kind, its place, the offending
//! text and the error's own suggestion, and points at the right tool when the input is a command
//! written as a function or an Author guess; a rejected name says why. Nothing is appended when a
//! request fails.

use std::sync::{Arc, mpsc::Receiver, mpsc::channel};

use acas_commands::effect::run_engine_job;
use acas_commands::{
    Action, AppState, McpOp, McpReply, McpRequest, McpRequestKind, Registry, ReplyTx, update,
};
use acas_engine::SimplifyOptions;

/// Applies `kind` to `state` and returns the reply.
fn reply_to(state: &mut AppState, kind: McpRequestKind) -> McpReply {
    let (tx, rx): (_, Receiver<McpReply>) = channel();
    let request = McpRequest {
        kind,
        reply: ReplyTx(Arc::new(tx)),
    };
    update(state, &Registry::builtin(), Action::Mcp(request));
    rx.try_recv()
        .expect("an immediate reply: an error answers at once, a run that parses is queued")
}

/// The error text of a request that fails with a text or parse reply.
fn error_of(state: &mut AppState, kind: McpRequestKind) -> String {
    match reply_to(state, kind) {
        McpReply::Text(Err(error)) | McpReply::Parse(Err(error)) => error,
        other => panic!("expected an error reply, got {other:?}"),
    }
}

/// The error of Simplify on `expr`.
fn simplify_error(expr: &str) -> String {
    let mut state = AppState::new();
    let error = error_of(
        &mut state,
        McpRequestKind::RunOp {
            expr: expr.to_owned(),
            op: McpOp::Simplify {
                options: SimplifyOptions::default(),
            },
            command: "simplify".to_owned(),
            time_limit_ms: 5000,
            order: None,
            transient: false,
        },
    );
    assert!(state.session.entries().is_empty(), "{expr}");
    error
}

/// The error of the `parse` tool on `expr`.
fn parse_error(expr: &str) -> String {
    let mut state = AppState::new();
    error_of(
        &mut state,
        McpRequestKind::Parse {
            expr: expr.to_owned(),
        },
    )
}

/// The error of `declare` of `name`.
fn declare_error(name: &str) -> String {
    let mut state = AppState::new();
    let error = error_of(
        &mut state,
        McpRequestKind::Declare {
            name: name.to_owned(),
            domain: "positive".to_owned(),
        },
    );
    assert!(state.session.entries().is_empty(), "{name:?}");
    error
}

/// The error of `declare_function` of `name` with `params`.
fn declare_function_error(name: &str, params: &[&str]) -> String {
    let mut state = AppState::new();
    let error = error_of(
        &mut state,
        McpRequestKind::DeclareFunction {
            name: name.to_owned(),
            params: params.iter().map(|p| (*p).to_owned()).collect(),
            body: "x".to_owned(),
        },
    );
    assert!(state.session.entries().is_empty(), "{name} {params:?}");
    error
}

#[test]
fn a_parse_error_names_its_kind_its_place_and_the_offending_text() {
    let error = parse_error("2 + * 3");
    assert!(error.contains("unexpected token"), "{error}");
    assert!(error.contains("bytes 4..5"), "{error}");
    assert!(error.contains("`*`"), "{error}");
}

#[test]
fn an_unexpected_end_quotes_no_text() {
    let error = parse_error("(1 - x");
    assert!(error.contains("unexpected end of input"), "{error}");
}

#[test]
fn the_suggestion_of_the_parse_error_is_part_of_the_message() {
    let error = parse_error("sin 2x");
    assert!(error.contains("ambiguous function argument"), "{error}");
    assert!(error.contains("write"), "{error}");
}

#[test]
fn a_command_written_as_a_function_points_at_the_tool_of_that_name() {
    for (expr, tool) in [
        ("simplify(x^2)", "simplify"),
        ("approximate(1/3)", "approximate"),
    ] {
        let error = simplify_error(expr);
        assert!(error.contains(&format!("`{tool}` tool")), "{expr}: {error}");
    }
    let error = parse_error("approximate(1/3)");
    assert!(error.contains("`approximate` tool"), "{error}");
}

#[test]
fn the_command_forms_parse_as_expressions() {
    for expr in [
        "solve(sin(x)=1/2,x)",
        "solve([x+y=27,x-y=5],[x,y])",
        "iterate(5-6/x,x,1.8,6)",
        "iterates(5-6/x,x,2)",
        "factor(x^2-1)",
        "expand((x+1)^3)",
        "[]",
    ] {
        let mut state = AppState::new();
        let reply = reply_to(
            &mut state,
            McpRequestKind::Parse {
                expr: expr.to_owned(),
            },
        );
        assert!(matches!(reply, McpReply::Parse(Ok(_))), "{expr}: {reply:?}");
    }
}

#[test]
fn a_command_form_with_the_wrong_number_of_arguments_names_the_count() {
    for expr in ["solve(x^2=4)", "factor(x, y)", "iterate(2*x, x, 1)"] {
        let error = parse_error(expr);
        assert!(error.contains("argument"), "{expr}: {error}");
    }
}

#[test]
fn a_trailing_equals_points_at_append() {
    let error = simplify_error("38*42=");
    assert!(error.contains("`append` tool"), "{error}");
    assert!(error.contains("trailing `=`"), "{error}");
}

#[test]
fn an_ordinary_parse_error_carries_no_pointer_to_a_tool() {
    let error = simplify_error("2 + * 3");
    assert!(!error.contains("tool"), "{error}");
}

#[test]
fn declare_says_why_a_name_is_refused() {
    let error = declare_error("pi");
    assert!(
        error.contains("`pi`") && error.contains("reserved"),
        "{error}"
    );
    let error = declare_error("i");
    assert!(
        error.contains("`i`") && error.contains("imaginary unit"),
        "{error}"
    );
    for name in ["2+x", "a b"] {
        let error = declare_error(name);
        assert!(
            error.contains(&format!("`{name}`")) && error.contains("not a single name"),
            "{error}"
        );
    }
    let error = declare_error("");
    assert!(error.contains("empty"), "{error}");
}

#[test]
fn declare_function_names_the_function_and_says_why() {
    let error = declare_function_error("sin", &["x"]);
    assert!(
        error.contains("`sin`") && error.contains("built-in function"),
        "{error}"
    );
    let error = declare_function_error("pi", &["x"]);
    assert!(
        error.contains("`pi`") && error.contains("reserved"),
        "{error}"
    );
}

#[test]
fn declare_function_names_the_parameter_and_says_why() {
    let error = declare_function_error("line", &["g", "h", "i", "j"]);
    assert!(
        error.contains("parameter `i`") && error.contains("imaginary unit"),
        "{error}"
    );
    let error = declare_function_error("f", &["x", "x"]);
    assert!(
        error.contains("parameter `x`") && error.contains("repeated"),
        "{error}"
    );
    let error = declare_function_error("f", &["sin"]);
    assert!(
        error.contains("parameter `sin`") && error.contains("built-in function"),
        "{error}"
    );
    let error = declare_function_error("f", &[]);
    assert!(error.contains("at least one parameter"), "{error}");
}

#[test]
fn an_engine_tool_gets_the_reason_the_engine_is_not_available() {
    let mut state = AppState::new();
    let (tx, rx): (_, Receiver<McpReply>) = channel();
    let request = McpRequest {
        kind: McpRequestKind::RunOp {
            expr: "x + x".to_owned(),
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
    let effects = update(&mut state, &Registry::builtin(), Action::Mcp(request));
    let job = run_engine_job(&effects).expect("an engine job");
    assert!(rx.try_recv().is_err(), "no reply before the engine answers");
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineUnavailable(job, "no host".to_owned()),
    );
    match rx.try_recv().expect("a reply") {
        McpReply::Text(Err(error)) => assert_eq!(error, "engine not available: no host"),
        other => panic!("expected a text error, got {other:?}"),
    }
}

#[test]
fn general_solve_takes_both_limits_or_neither() {
    for (lower, upper) in [(Some("0"), None), (None, Some("1"))] {
        let mut state = AppState::new();
        let error = error_of(
            &mut state,
            McpRequestKind::RunOp {
                expr: "sin(x) = 0".to_owned(),
                op: McpOp::SolveGeneral {
                    var: None,
                    lower: lower.map(str::to_owned),
                    upper: upper.map(str::to_owned),
                },
                command: "solve_general".to_owned(),
                time_limit_ms: 5000,
                order: None,
                transient: false,
            },
        );
        assert_eq!(error, "give both lower and upper, or neither");
        assert!(state.session.entries().is_empty());
    }
}

#[test]
fn open_refuses_a_file_with_an_unreadable_entry() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = dir.path().join("bad.acas");
    let file = r#"{ "format": "akinocas-session", "format_version": 1,
        "settings": { "input_mode": "character", "implicit_mul": "normal", "domain": "real",
            "angle_unit": "radian", "assumptions": [] },
        "entries": [ { "id": 1, "text": "trace(v) := v^2",
            "provenance": { "type": "authored" } } ] }"#;
    std::fs::write(&path, file).expect("writes");
    let mut state = AppState::new();
    let error = error_of(
        &mut state,
        McpRequestKind::Open {
            path: path.display().to_string(),
        },
    );
    assert_eq!(
        error,
        "entry #1: the entry text \"trace(v) := v^2\" does not parse as a canonical \
         expression: this name is reserved at bytes 0..5"
    );
    assert!(state.session.entries().is_empty());
    assert_eq!(state.form, None);
    assert_eq!(state.file, None);
}

#[test]
fn library_names_the_topics_it_knows() {
    let mut state = AppState::new();
    let kind = McpRequestKind::Library {
        topic: Some("nothing".to_string()),
    };
    let error = error_of(&mut state, kind);
    assert!(
        error.starts_with("unknown library topic nothing; the topics are: lines, "),
        "{error}"
    );
    assert!(error.contains("triangles"), "{error}");
    assert!(state.session.entries().is_empty());
}

#[test]
fn library_adds_nothing_on_a_clash() {
    let mut state = AppState::new();
    let expr = acas_expr::parse_canonical("heron := 2").expect("parses");
    state
        .session
        .append(expr, None, acas_session::Provenance::Authored);
    let kind = McpRequestKind::Library {
        topic: Some("triangles".to_string()),
    };
    assert_eq!(
        error_of(&mut state, kind),
        "Triangles: heron is already defined in #1; delete that entry first"
    );
    assert_eq!(state.session.entries().len(), 1);
}

/// The error of `plot` on `expr`, below the definition of `g` as the derivative of `x^3`.
fn plot_error(expr: &str) -> String {
    let mut state = AppState::new();
    reply_to(
        &mut state,
        McpRequestKind::Define {
            lhs: "g(x)".to_owned(),
            rhs: "diff(x^3, x)".to_owned(),
        },
    );
    let reply = reply_to(
        &mut state,
        McpRequestKind::PlotAdd {
            exprs: vec![expr.to_owned()],
            transient: true,
            set_view: false,
            xmin: None,
            xmax: None,
            ymin: None,
            ymax: None,
            width: None,
            height: None,
            t_min: None,
            t_max: None,
            points: None,
        },
    );
    assert!(state.session.curves().is_empty(), "{expr}");
    match reply {
        McpReply::Plot(Err(error)) => error,
        other => panic!("{expr}: expected an error reply, got {other:?}"),
    }
}

#[test]
fn plot_asks_to_simplify_what_the_engine_evaluates() {
    for expr in [
        "g(2x)",
        "g(x) + 1",
        "diff(x^3, x)",
        "[g(2x), x, 1]",
        "int(2x, x)",
        "sum(x^k, k, 0, 3)",
        "prod(x + k, k, 0, 3)",
        "lim(x + h, h, 0)",
        "taylor(sin(x), x, 0, 3)",
        "iterate(2t, t, x, 3)",
    ] {
        assert_eq!(
            plot_error(expr),
            "cannot plot this as written; simplify it first and plot the result",
            "{expr}"
        );
    }
}

#[test]
fn plot_keeps_the_reason_for_what_simplify_cannot_change() {
    assert_eq!(plot_error("erf(x)"), "cannot plot erf");
    assert_eq!(plot_error("x /= 1"), "cannot plot an inequality");
}
