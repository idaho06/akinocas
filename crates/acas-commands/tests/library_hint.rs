//! The hint for a call of a function that a library topic defines and the session does not: the
//! line reads it as a product, or does not parse.

use std::sync::{Arc, mpsc::channel};

use acas_commands::{
    Action, AppState, CommandId, McpReply, McpRequest, McpRequestKind, Mode, Registry, ReplyTx,
    update,
};
use acas_expr::parser::InputMode;

mod common;
use common::{registry, status};

const MEAN: &str = "did you mean the function `mean`? Load it from \
Library ▸ Statistics ▸ Descriptive statistics or Library ▸ Statistics ▸ Regression";
const PROJECTION: &str = "did you mean the function `projection`? Load it from Library ▸ Vectors ▸ Vectors and rotations";
const FIT: &str = "did you mean the function `fit_line` or `fit_poly`? Load them from \
Library ▸ Statistics ▸ Regression";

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

fn mcp_append(line: &str) -> Result<String, String> {
    let (tx, rx) = channel();
    let request = McpRequest {
        kind: McpRequestKind::Append {
            text: line.to_owned(),
        },
        reply: ReplyTx(Arc::new(tx)),
    };
    update(
        &mut AppState::new(),
        &Registry::builtin(),
        Action::Mcp(request),
    );
    match rx.recv().expect("a reply") {
        McpReply::Text(result) => result,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_library_function_read_as_a_product_names_its_topics() {
    for line in [
        "mean([1,3,2])",
        "2mean([1,3,2])",
        "1 + mean (v)",
        "y := mean(v)",
    ] {
        let mut state = AppState::new();
        accept(&mut state, line);
        assert_eq!(status(&state), MEAN, "{line}");
        assert!(state.status_line(&registry()).warning, "{line}");
        assert_eq!(state.session.entries().len(), 1, "{line}");
    }
}

#[test]
fn a_library_function_in_a_line_that_does_not_parse_is_named() {
    let mut state = AppState::new();
    accept(&mut state, "projection([1,2],[3,4])");
    assert_eq!(state.session.entries().len(), 0);
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(status(&state), PROJECTION);
}

#[test]
fn a_name_with_an_underscore_is_found() {
    let status = after(&["variance_sample([1,2,3])"]);
    assert!(
        status.contains("the function `variance_sample`"),
        "{status}"
    );
}

#[test]
fn a_defined_name_and_a_definition_of_it_are_silent() {
    assert!(!after(&["mean(v) := v"]).contains("did you mean"));
    assert!(!after(&["mean(v) := v", "mean([1,2])"]).contains("did you mean"));
}

#[test]
fn a_name_without_a_call_or_outside_the_library_is_silent() {
    for line in [
        "mean",
        "mean + 1",
        "x(x+1)",
        "amean(v)",
        "\"mean(v) is the mean",
    ] {
        assert!(!after(&[line]).contains("did you mean"), "{line}");
    }
}

#[test]
fn word_mode_warns_too() {
    let mut state = AppState::new();
    update(
        &mut state,
        &Registry::builtin(),
        Action::SetSetting(acas_commands::Setting::InputMode(InputMode::Word)),
    );
    accept(&mut state, "mean([1,3,2])");
    assert_eq!(status(&state), MEAN);
}

#[test]
fn mcp_replies_carry_the_hint() {
    let reply = mcp_append("mean([1,3,2])").expect("appends");
    assert!(reply.ends_with(&format!("\nwarning: {MEAN}")), "{reply}");
    let error = mcp_append("projection([1,2],[3,4])").expect_err("does not parse");
    assert!(error.contains(PROJECTION), "{error}");
}

#[test]
fn every_mcp_tool_that_cannot_parse_a_call_names_its_topics() {
    let (tx, rx) = channel();
    let request = McpRequest {
        kind: McpRequestKind::Parse {
            expr: "projection([1,2],[3,4])".to_owned(),
        },
        reply: ReplyTx(Arc::new(tx)),
    };
    update(
        &mut AppState::new(),
        &Registry::builtin(),
        Action::Mcp(request),
    );
    let McpReply::Parse(Err(error)) = rx.recv().expect("a reply") else {
        panic!("a parse error expected");
    };
    assert!(error.contains(PROJECTION), "{error}");
}

#[test]
fn fit_points_to_the_regression_functions() {
    for line in ["fit([[x, a x+b], [2,3], [-1,1]])", "fit(x)", "y := fit(v)"] {
        assert_eq!(after(&[line]), FIT, "{line}");
    }
}

#[test]
fn fit_in_a_line_that_does_not_parse_gets_only_the_regression_hint() {
    let mut state = AppState::new();
    accept(&mut state, "fit([1,2], [3,4])");
    assert_eq!(state.session.entries().len(), 0);
    assert_eq!(status(&state), FIT);
}

#[test]
fn a_defined_fit_is_silent() {
    assert!(!after(&["fit(v) := v", "fit([1,2])"]).contains("did you mean"));
}
