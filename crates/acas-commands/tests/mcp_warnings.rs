//! The warnings an MCP reply carries about its expression arguments: a `warning:` line after a
//! text reply, and the engine output's warning for a reply that comes from a job.

use std::sync::{Arc, mpsc::Receiver, mpsc::channel};

use acas_commands::{
    Action, AppState, Effect, McpOp, McpReply, McpRequest, McpRequestKind, Registry, ReplyTx,
    update,
};
use acas_engine::{Branch, EngineError, EngineOutput, EngineResponse, SimplifyOptions};
use acas_expr::build::*;

const SUBSCRIPT: &str = "did you mean a subscript `x_0`?";

fn send(state: &mut AppState, kind: McpRequestKind) -> (Vec<Effect>, Receiver<McpReply>) {
    let (tx, rx) = channel();
    let request = McpRequest {
        kind,
        reply: ReplyTx(Arc::new(tx)),
    };
    let effects = update(state, &Registry::builtin(), Action::Mcp(request));
    (effects, rx)
}

/// The text reply to a request that needs no job.
fn text(kind: McpRequestKind) -> String {
    let (effects, rx) = send(&mut AppState::new(), kind);
    assert!(effects.is_empty(), "{effects:?}");
    match rx.recv().expect("a reply") {
        McpReply::Text(Ok(text)) => text,
        other => panic!("{other:?}"),
    }
}

fn append(line: &str) -> McpRequestKind {
    McpRequestKind::Append {
        text: line.to_owned(),
    }
}

fn simplify(expr: &str) -> McpRequestKind {
    McpRequestKind::RunOp {
        expr: expr.to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    }
}

/// The reply to `kind` once its one job answers `response`.
fn answered(kind: McpRequestKind, response: EngineResponse) -> McpReply {
    let mut state = AppState::new();
    let (effects, rx) = send(&mut state, kind);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(*job, response),
    );
    rx.recv().expect("a reply")
}

fn output(warning: Option<&str>) -> EngineResponse {
    Ok(EngineOutput {
        results: vec![int(1)],
        note: None,
        warning: warning.map(str::to_owned).map(Into::into),
    })
}

fn engine_warning(reply: McpReply) -> Option<String> {
    match reply {
        McpReply::Engine {
            response: Ok(output),
            ..
        } => output.warning.map(String::from),
        other => panic!("{other:?}"),
    }
}

#[test]
fn append_adds_a_warning_line() {
    let reply = text(append("x0+1"));
    assert!(reply.starts_with("#1"), "{reply}");
    assert!(
        reply.ends_with(&format!("\nwarning: {SUBSCRIPT}")),
        "{reply}"
    );
}

#[test]
fn a_line_that_reads_as_written_has_no_warning() {
    let reply = text(append("x_0+1"));
    assert!(!reply.contains("warning"), "{reply}");
}

#[test]
fn definitions_and_declarations_warn_about_their_expressions() {
    for kind in [
        McpRequestKind::Define {
            lhs: "y".to_owned(),
            rhs: "x0".to_owned(),
        },
        McpRequestKind::DeclareFunction {
            name: "f".to_owned(),
            params: vec!["t".to_owned()],
            body: "t + x0".to_owned(),
        },
        McpRequestKind::DeclareVector {
            name: "v".to_owned(),
            values: vec!["x0".to_owned()],
        },
        McpRequestKind::DeclareMatrix {
            name: "m".to_owned(),
            rows: vec![vec!["x0".to_owned()]],
        },
    ] {
        let reply = text(kind);
        assert!(
            reply.ends_with(&format!("\nwarning: {SUBSCRIPT}")),
            "{reply}"
        );
    }
}

#[test]
fn several_arguments_share_one_warning_line() {
    let reply = text(McpRequestKind::DeclareVector {
        name: "v".to_owned(),
        values: vec!["a1".to_owned(), "b1".to_owned()],
    });
    assert_eq!(reply.matches("warning:").count(), 1, "{reply}");
    assert!(
        reply.contains("`a_1`") && reply.contains("`b_1`"),
        "{reply}"
    );
}

#[test]
fn an_engine_reply_carries_the_warning_before_the_engines() {
    assert_eq!(
        engine_warning(answered(simplify("x0+1"), output(None))),
        Some(SUBSCRIPT.to_owned())
    );
    assert_eq!(
        engine_warning(answered(simplify("x0+1"), output(Some("engine warning")))),
        Some(format!("{SUBSCRIPT}; engine warning"))
    );
    assert_eq!(
        engine_warning(answered(simplify("x+1"), output(None))),
        None
    );
}

#[test]
fn an_engine_error_stays_an_error() {
    let reply = answered(
        simplify("x0+1"),
        Err(EngineError::Math("no answer".to_owned().into())),
    );
    assert!(
        matches!(
            reply,
            McpReply::Engine {
                response: Err(_),
                ..
            }
        ),
        "{reply:?}"
    );
}

#[test]
fn a_guess_replies_its_entry_and_the_warning() {
    let reply = answered(append("x0+1 ="), output(None));
    let McpReply::Text(Ok(line)) = reply else {
        panic!("{reply:?}");
    };
    assert!(line.starts_with("#1"), "{line}");
    assert!(line.ends_with(&format!("\nwarning: {SUBSCRIPT}")), "{line}");
}

#[test]
fn substitute_warns_about_its_arguments() {
    let (effects, rx) = send(
        &mut AppState::new(),
        McpRequestKind::Substitute {
            expr: "x0 + y".to_owned(),
            pairs: vec![("y".to_owned(), "1".to_owned())],
            transient: false,
        },
    );
    assert!(effects.is_empty(), "{effects:?}");
    let reply = rx.recv().expect("a reply");
    assert!(
        format!("{reply:?}").contains("a subscript `x_0`"),
        "{reply:?}"
    );
}

const INDEX: &str = "`a_k` is one name, the same for every `k`";

/// The bounded and limit tools, which take the variable apart from the body.
fn binder_tool(body: &str, op: McpOp) -> McpRequestKind {
    McpRequestKind::RunOp {
        expr: body.to_owned(),
        op,
        command: "sum".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    }
}

#[test]
fn the_binder_tools_warn_about_a_subscript_equal_to_their_variable() {
    let var = || "k".to_owned();
    let bound = |text: &str| Some(text.to_owned());
    for op in [
        McpOp::Sum {
            var: var(),
            lower: bound("1"),
            upper: bound("3"),
            branch: Branch::Principal,
        },
        McpOp::Product {
            var: var(),
            lower: bound("1"),
            upper: bound("3"),
            branch: Branch::Principal,
        },
        McpOp::Limit {
            var: var(),
            at: "inf".to_owned(),
            side: None,
            branch: Branch::Principal,
        },
    ] {
        assert_eq!(
            engine_warning(answered(binder_tool("a_k", op), output(None))),
            Some(INDEX.to_owned())
        );
    }
}

#[test]
fn a_typed_binder_warns_once() {
    assert_eq!(
        engine_warning(answered(simplify("sum(a_k, k, 1, 3)"), output(None))),
        Some(INDEX.to_owned())
    );
}

#[test]
fn arguments_with_the_same_warnings_carry_them_once() {
    let text = "x0 + f(t)";
    let op = McpOp::Limit {
        var: "x".to_owned(),
        at: text.to_owned(),
        side: None,
        branch: Branch::Principal,
    };
    let warning = engine_warning(answered(binder_tool(text, op), output(None))).expect("a warning");
    assert_eq!(warning.matches(SUBSCRIPT).count(), 1, "{warning}");
    assert_eq!(warning.matches("is not a function").count(), 1, "{warning}");
}

#[test]
fn a_sentence_shared_by_two_arguments_is_carried_once() {
    let op = McpOp::Limit {
        var: "x".to_owned(),
        at: "x0 + f(t)".to_owned(),
        side: None,
        branch: Branch::Principal,
    };
    let warning =
        engine_warning(answered(binder_tool("f(t)", op), output(None))).expect("a warning");
    assert_eq!(warning.matches("is not a function").count(), 1, "{warning}");
}

#[test]
fn append_warns_about_words_read_as_products() {
    let reply = text(append("range(x^3)"));
    assert!(
        reply.contains("warning: `range` is not a function, so `range(x^3)` is a product"),
        "{reply}"
    );
    let reply = text(append("sin(x) or cos(x)"));
    assert!(
        reply.contains("warning: there are no boolean operators: `or` is a product"),
        "{reply}"
    );
}
