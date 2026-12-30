//! The warning for `name(…)` where `name` is no function: the line reads it as a product, or
//! does not parse.

use std::sync::{Arc, mpsc::channel};

use acas_commands::{
    Action, AppState, CommandId, Effect, McpOp, McpReply, McpRequest, McpRequestKind, Mode,
    Registry, ReplyTx, update,
};
use acas_engine::{Branch, EngineOutput};
use acas_expr::build::*;
use acas_expr::parser::InputMode;

mod common;
use common::status;

/// The message for the call `call` of `name`.
fn product(name: &str, call: &str) -> String {
    format!("`{name}` is not a function, so `{call}` is a product")
}

/// Accepts `line` from the author line.
fn accept(state: &mut AppState, line: &str) {
    state.mode = Mode::Author;
    state.author = line.to_string();
    update(
        state,
        &Registry::builtin(),
        Action::Run(CommandId::new("author.accept")),
    );
}

fn after(lines: &[&str]) -> String {
    let mut state = AppState::new();
    for line in lines {
        accept(&mut state, line);
    }
    status(&state)
}

#[test]
fn a_call_of_one_variable_or_number_warns() {
    for (line, name, call) in [
        ("f(x)", "f", "f(x)"),
        ("1 + f (t)", "f", "f (t)"),
        ("f(2)", "f", "f(2)"),
        ("f(-1)", "f", "f(-1)"),
        ("f(x_0)", "f", "f(x_0)"),
        ("speed(t)", "speed", "speed(t)"),
        ("f_1(x)", "f_1", "f_1(x)"),
        ("f(x) = x^2", "f", "f(x)"),
        ("g(x) := f(x) + 1", "f", "f(x)"),
    ] {
        assert_eq!(after(&[line]), product(name, call), "{line}");
    }
}

#[test]
fn a_call_of_the_variable_of_a_diff_int_or_lim_warns() {
    for (line, call) in [
        ("int(f(x+1), x)", "f(x+1)"),
        ("diff(f(2x), x)", "f(2x)"),
        ("dif(f(2x), x)", "f(2x)"),
        ("lim(f(1/n), n, inf)", "f(1/n)"),
        ("int(f(x^2) x, x, 0, 1)", "f(x^2)"),
    ] {
        assert_eq!(after(&[line]), product("f", call), "{line}");
    }
}

#[test]
fn each_name_is_told_once() {
    assert_eq!(
        after(&["int(f(x) diff(g(x), x) f(x), x, 0, 1)"]),
        format!("{}; {}", product("f", "f(x)"), product("g", "g(x)"))
    );
}

#[test]
fn word_mode_warns_too() {
    let mut state = AppState::new();
    update(
        &mut state,
        &Registry::builtin(),
        Action::SetSetting(acas_commands::Setting::InputMode(InputMode::Word)),
    );
    accept(&mut state, "ff(x)");
    assert_eq!(status(&state), product("ff", "ff(x)"));
}

#[test]
fn a_product_that_reads_as_meant_is_silent() {
    for line in [
        "x(x+1)",
        "a(b+c)",
        "k(k-1)",
        "f(x+1)",
        "2(x)",
        "x(x)",
        "e(x)",
        "pi(2)",
        "sin(x)",
        "xsin(x)",
        "f(ab)",
        "int(x(x+1), x)",
        "solve(a(x-1) = 2, x)",
        "f(y) := y",
        "f(x) := f(x-1)",
        "\"f(x) is a comment",
    ] {
        let status = after(&[line]);
        assert!(!status.contains("is not a function"), "{line}: {status}");
    }
    let status = after(&["f(y) := y^2", "f(x)"]);
    assert!(!status.contains("is not a function"), "{status}");
}

#[test]
fn a_library_function_keeps_its_own_hint() {
    let status = after(&["mean(v)"]);
    assert!(
        status.contains("did you mean the function `mean`"),
        "{status}"
    );
    assert!(!status.contains("is not a function"), "{status}");
}

#[test]
fn a_call_of_several_arguments_that_does_not_parse_offers_the_definition() {
    let mut state = AppState::new();
    accept(&mut state, "f(x, y) + 1");
    assert!(state.session.entries().is_empty());
    assert_eq!(
        status(&state),
        "`f` is not a function; define it with `f(x, y) := …`"
    );
}

/// The warning of the engine reply to `op` on `expr`.
fn mcp_warning(expr: &str, op: McpOp) -> Option<String> {
    let mut state = AppState::new();
    let (tx, rx) = channel();
    let request = McpRequest {
        kind: McpRequestKind::RunOp {
            expr: expr.to_owned(),
            op,
            command: "tool".to_owned(),
            time_limit_ms: 5000,
            order: None,
            transient: false,
        },
        reply: ReplyTx(Arc::new(tx)),
    };
    let effects = update(&mut state, &Registry::builtin(), Action::Mcp(request));
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let output = EngineOutput {
        results: vec![int(1)],
        note: None,
        warning: None,
    };
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(*job, Ok(output)),
    );
    match rx.recv().expect("a reply") {
        McpReply::Engine {
            response: Ok(output),
            ..
        } => output.warning.map(String::from),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_calculus_tools_count_their_variable() {
    let var = || "x".to_owned();
    for op in [
        McpOp::Integrate {
            var: var(),
            lower: None,
            upper: None,
            branch: Branch::Principal,
        },
        McpOp::Limit {
            var: var(),
            at: "0".to_owned(),
            side: None,
            branch: Branch::Principal,
        },
    ] {
        assert_eq!(mcp_warning("f(x+1)", op), Some(product("f", "f(x+1)")));
    }
}

#[test]
fn arguments_that_are_no_parameters_offer_no_definition_template() {
    for line in ["f(1, 2)", "f(x+1, y)", "f(x, x)", "f(pi, e)"] {
        assert_eq!(
            after(&[line]),
            "`f` is not a function; define it first",
            "{line}"
        );
    }
}
