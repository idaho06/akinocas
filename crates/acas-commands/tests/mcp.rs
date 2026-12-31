//! `Action::Mcp`: the requests the MCP server sends in windowed mode, handled in `update()` —
//! the runtime is simulated, as in update_engine.rs: a test takes the `RunEngine` effect and
//! answers with `EngineDone`.

use std::sync::{Arc, mpsc::Receiver, mpsc::channel};

use acas_commands::{
    Action, AppState, Effect, McpOp, McpReply, McpRequest, McpRequestKind, ParsedForms,
    Preferences, Registry, ReplyTx, update,
};
use acas_engine::{
    Branch, EngineError, EngineOp, EngineOutput, EvalOrder, LogMode, SimplifyOptions, TrigMode,
};
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, MathTheme, NumberStyle, print_canonical, print_latex, print_mathml};
use acas_session::{AngleUnit, PanePlace, PlotView, Provenance};

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// Builds the action and its reply receiver.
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

fn apply(state: &mut AppState, req: McpRequest) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Mcp(req))
}

fn text_reply(rx: &Receiver<McpReply>) -> Result<String, String> {
    match rx.recv().expect("a reply") {
        McpReply::Text(result) => result,
        other => panic!("expected a text reply, got {other:?}"),
    }
}

fn parse_reply(rx: &Receiver<McpReply>) -> Result<ParsedForms, String> {
    match rx.recv().expect("a reply") {
        McpReply::Parse(result) => result,
        other => panic!("expected a parse reply, got {other:?}"),
    }
}

#[test]
fn run_op_takes_the_given_order_over_the_preference() {
    let order_of = |preferred: EvalOrder, given: Option<EvalOrder>| {
        let mut state = AppState::new();
        state.prefs.evaluation_order = preferred;
        let (req, _rx) = request(McpRequestKind::RunOp {
            expr: "2x+3x".to_owned(),
            op: McpOp::Simplify {
                options: SimplifyOptions::default(),
            },
            command: "simplify".to_owned(),
            time_limit_ms: 5000,
            order: given,
            transient: false,
        });
        let effects = apply(&mut state, req);
        let [Effect::RunEngine(_, engine_req)] = effects.as_slice() else {
            panic!("{effects:?}");
        };
        engine_req.order
    };
    assert_eq!(order_of(EvalOrder::Whole, None), EvalOrder::Whole);
    assert_eq!(
        order_of(EvalOrder::InnermostFirst, None),
        EvalOrder::InnermostFirst
    );
    assert_eq!(
        order_of(EvalOrder::Whole, Some(EvalOrder::InnermostFirst)),
        EvalOrder::InnermostFirst
    );
    assert_eq!(
        order_of(EvalOrder::InnermostFirst, Some(EvalOrder::Whole)),
        EvalOrder::Whole
    );
}

#[test]
fn run_op_starts_a_job_with_the_given_limit_and_replies_on_engine_done() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: "2x+3x".to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, engine_req)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(engine_req.time_limit_ms, 5000, "{engine_req:?}");
    assert_eq!(
        engine_req.op,
        EngineOp::Simplify {
            expr: typed("2x+3x"),
            options: SimplifyOptions::default()
        },
        "{engine_req:?}"
    );
    let response = Ok(EngineOutput {
        results: vec![int(5)],
        note: None,
        warning: None,
    });
    let effects = update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(*job, response.clone()),
    );
    assert!(effects.is_empty(), "{effects:?}");
    // The reply names the first result entry's position, which landed as #1.
    let reply = rx.recv().expect("a reply");
    let McpReply::Engine {
        response: got,
        entry,
        ..
    } = &reply
    else {
        panic!("{reply:?}");
    };
    assert_eq!(*got, response);
    assert_eq!(*entry, Some(1), "the result landed as #1: {reply:?}");
    // The result landed as an entry with the tool's provenance.
    let entries = state.session.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    let Provenance::Command { command, .. } = &entries[0].provenance else {
        panic!("{:?}", entries[0].provenance);
    };
    assert_eq!(command, "simplify");
}

#[test]
fn run_op_replies_the_engine_error_too_and_appends_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: "x".to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(*job, Err(EngineError::Timeout)),
    );
    assert_eq!(
        rx.recv().expect("a reply"),
        McpReply::Engine {
            response: Err(EngineError::Timeout),
            entry: None,
            style: NumberStyle::new(10, 10),
        }
    );
    assert!(state.session.entries().is_empty());
}

#[test]
fn append_parses_appends_and_replies_the_line() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "38*42".to_owned(),
    });
    apply(&mut state, req);
    let line = text_reply(&rx).expect("ok");
    assert!(line.contains("#1"), "{line}");
    assert!(line.contains("38*42"), "{line}");
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn append_parse_error_replies_err_and_adds_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "2+".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_err());
    assert!(state.session.entries().is_empty());
}

#[test]
fn append_with_a_leading_quote_appends_a_comment_and_replies_the_line() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x".to_owned(),
    });
    apply(&mut state, req);
    text_reply(&rx).expect("ok");
    let (req, rx) = request(McpRequestKind::Append {
        text: "\"hello #1".to_owned(),
    });
    let effects = apply(&mut state, req);
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(text_reply(&rx).as_deref(), Ok("#2: hello #1"));
    assert_eq!(state.session.entries().len(), 2);
}

#[test]
fn entries_show_a_comment_link_as_its_current_position() {
    let mut state = AppState::new();
    for text in ["x", "y", "\"see #2"] {
        let (req, rx) = request(McpRequestKind::Append {
            text: text.to_owned(),
        });
        apply(&mut state, req);
        text_reply(&rx).expect("ok");
    }
    let second = state.session.by_position(2).expect("#2").id;
    state.session.move_to(second, 1).expect("moves");
    let (req, rx) = request(McpRequestKind::Entry { n: 3 });
    apply(&mut state, req);
    assert_eq!(text_reply(&rx).as_deref(), Ok("#3: see #1"));
}

#[test]
fn append_of_an_empty_comment_replies_an_error_and_adds_nothing() {
    for text in ["\"", "\"  "] {
        let mut state = AppState::new();
        let (req, rx) = request(McpRequestKind::Append {
            text: text.to_owned(),
        });
        apply(&mut state, req);
        assert_eq!(text_reply(&rx), Err("empty comment".to_owned()), "{text:?}");
        assert!(state.session.entries().is_empty(), "{text:?}");
    }
}

#[test]
fn append_of_a_comment_with_a_missing_link_replies_an_error_and_adds_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "\"see #9".to_owned(),
    });
    apply(&mut state, req);
    let error = text_reply(&rx).expect_err("an error");
    assert!(error.contains("no entry #9"), "{error}");
    assert!(state.session.entries().is_empty());
}

#[test]
fn append_of_a_comment_is_accepted_while_a_job_runs() {
    let mut state = AppState::new();
    let (_job, _rx) = append_job(&mut state, "38*42 =");
    let (req, rx) = request(McpRequestKind::Append {
        text: "\"note".to_owned(),
    });
    let effects = apply(&mut state, req);
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(text_reply(&rx).as_deref(), Ok("#1: note"));
}

/// Starts `append` of `text` and returns the engine job it started, with the reply receiver.
fn append_job(state: &mut AppState, text: &str) -> (acas_commands::JobId, Receiver<McpReply>) {
    let (req, rx) = request(McpRequestKind::Append {
        text: text.to_owned(),
    });
    let effects = apply(state, req);
    let [Effect::RunEngine(job, engine_req)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert_eq!(
        engine_req.op,
        EngineOp::Simplify {
            expr: typed("38*42"),
            options: SimplifyOptions::default()
        },
        "{engine_req:?}"
    );
    (*job, rx)
}

#[test]
fn append_with_a_trailing_equals_stores_the_expression_equal_to_its_simplification() {
    let mut state = AppState::new();
    let (job, rx) = append_job(&mut state, "38*42 =");
    // Nothing is appended and nothing is replied before the engine answers.
    assert!(state.session.entries().is_empty());
    assert!(rx.try_recv().is_err());
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(
            job,
            Ok(EngineOutput {
                results: vec![int(1596)],
                note: None,
                warning: None,
            }),
        ),
    );
    let line = text_reply(&rx).expect("ok");
    assert!(line.contains("#1"), "{line}");
    assert!(line.contains("38*42 = 1596"), "{line}");
    let entries = state.session.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].expr(), Some(&eq(typed("38*42"), int(1596))));
    assert_eq!(entries[0].input.as_deref(), Some("38*42 ="));
    assert_eq!(entries[0].provenance, Provenance::Authored);
}

#[test]
fn append_with_a_trailing_equals_replies_the_engine_error_and_appends_nothing() {
    let mut state = AppState::new();
    let (job, rx) = append_job(&mut state, "38*42 =");
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(job, Err(EngineError::Timeout)),
    );
    assert!(text_reply(&rx).is_err());
    assert!(state.session.entries().is_empty());
    assert!(!state.busy());
}

#[test]
fn append_with_a_trailing_equals_of_a_relation_appends_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Define {
        lhs: "q".to_owned(),
        rhs: "(x = 1)".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Append {
        text: "q =".to_owned(),
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    // `q = (x = 1)` is a relation with a relation side, which typing refuses.
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(
            *job,
            Ok(EngineOutput {
                results: vec![typed("x = 1")],
                note: None,
                warning: None,
            }),
        ),
    );
    let error = text_reply(&rx).expect_err("refused");
    assert!(error.contains("a relation cannot be used here"), "{error}");
    assert_eq!(state.session.entries().len(), 1, "the definition only");
    assert!(!state.busy());
}

#[test]
fn append_with_a_trailing_equals_is_refused_while_a_job_runs() {
    let mut state = AppState::new();
    let (_job, _rx) = append_job(&mut state, "38*42 =");
    let (req, rx) = request(McpRequestKind::Append {
        text: "38*42 =".to_owned(),
    });
    let effects = apply(&mut state, req);
    assert!(effects.is_empty(), "{effects:?}");
    assert!(text_reply(&rx).is_err());
}

#[test]
fn append_with_an_equals_after_a_relation_or_definition_is_an_error_and_starts_no_job() {
    for text in ["x = 2 =", "f := 3 =", "="] {
        let mut state = AppState::new();
        let (req, rx) = request(McpRequestKind::Append {
            text: text.to_owned(),
        });
        let effects = apply(&mut state, req);
        assert!(effects.is_empty(), "{text}: {effects:?}");
        assert!(text_reply(&rx).is_err(), "{text}");
        assert!(state.session.entries().is_empty(), "{text}");
    }
}

#[test]
fn parse_returns_the_three_forms_and_adds_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Parse {
        expr: "2x+3x".to_owned(),
    });
    let effects = apply(&mut state, req);
    let forms = parse_reply(&rx).expect("ok");
    let expr = typed("2x+3x");
    assert_eq!(forms.canonical, print_canonical(&expr), "{forms:?}");
    assert_eq!(forms.latex, print_latex(&expr), "{forms:?}");
    assert_eq!(
        forms.mathml,
        print_mathml(&expr, None, &MathTheme::default()),
        "{forms:?}"
    );
    assert!(effects.is_empty(), "{effects:?}");
    assert!(state.session.entries().is_empty());
}

#[test]
fn parse_error_replies_err_and_adds_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Parse {
        expr: "(1 - x".to_owned(),
    });
    apply(&mut state, req);
    let error = parse_reply(&rx).expect_err("a parse error");
    assert!(!error.is_empty(), "{error}");
    assert!(state.session.entries().is_empty());
}

#[test]
fn entries_lists_and_entry_picks_one() {
    let mut state = AppState::new();
    for text in ["x", "y"] {
        let (req, rx) = request(McpRequestKind::Append {
            text: text.to_owned(),
        });
        apply(&mut state, req);
        rx.recv().expect("a reply");
    }
    let (req, rx) = request(McpRequestKind::Entries);
    apply(&mut state, req);
    let list = text_reply(&rx).expect("ok");
    assert!(list.contains("#1"), "{list}");
    assert!(list.contains("#2"), "{list}");
    let (req, rx) = request(McpRequestKind::Entry { n: 2 });
    apply(&mut state, req);
    let line = text_reply(&rx).expect("ok");
    assert!(line.contains("#2"), "{line}");
    assert!(line.contains('y'), "{line}");
    let (req, rx) = request(McpRequestKind::Entry { n: 9 });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_err());
}

#[test]
fn steps_replies_the_entry_line_and_its_origin() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x^2".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Steps { n: 1 });
    apply(&mut state, req);
    let text = text_reply(&rx).expect("ok");
    assert!(text.contains("#1: x^2"), "{text}");
    assert!(text.contains("from: typed"), "{text}");
    let (req, rx) = request(McpRequestKind::Steps { n: 9 });
    apply(&mut state, req);
    assert_eq!(text_reply(&rx), Err("no entry #9".to_owned()));
}

#[test]
fn steps_of_a_command_result_names_the_tool() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: "2x+3x".to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(
            *job,
            Ok(EngineOutput {
                results: vec![int(5)],
                note: None,
                warning: None,
            }),
        ),
    );
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Steps { n: 1 });
    apply(&mut state, req);
    let text = text_reply(&rx).expect("ok");
    assert!(text.contains("#1: 5"), "{text}");
    assert!(text.contains("from: simplify(typed)"), "{text}");
}

#[test]
fn run_op_records_the_referenced_entries_as_the_results_inputs() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x^2".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let first_id = state.session.entries()[0].id;
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: "#1 + #1 + 1".to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(
            *job,
            Ok(EngineOutput {
                results: vec![int(2)],
                note: None,
                warning: None,
            }),
        ),
    );
    rx.recv().expect("a reply");
    let entries = state.session.entries();
    assert_eq!(entries.len(), 2, "{entries:?}");
    let Provenance::Command { inputs, .. } = &entries[1].provenance else {
        panic!("{:?}", entries[1].provenance);
    };
    // The `#1` references of the input text are the result's inputs, deduplicated.
    assert_eq!(inputs, &vec![first_id], "{:?}", entries[1].provenance);
    // And `steps` names them.
    let (req, rx) = request(McpRequestKind::Steps { n: 2 });
    apply(&mut state, req);
    let text = text_reply(&rx).expect("ok");
    assert!(text.contains("from: simplify(#1)"), "{text}");
}

#[test]
fn reset_clears_the_session() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Reset);
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    assert!(state.session.entries().is_empty());
}

#[test]
fn define_appends_a_working_definition() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Define {
        lhs: "f(x)".to_owned(),
        rhs: "x^2".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    assert!(
        parse("f(3)", &state.session.parse_context()).is_ok(),
        "the definition is in the parse context"
    );
}

#[test]
fn declare_positive_becomes_an_assumption() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Declare {
        name: "x".to_owned(),
        domain: "positive".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    assert!(
        state.session.assumptions().iter().any(|a| a == "x > 0"),
        "{:?}",
        state.session.assumptions()
    );
}

#[test]
fn declare_unknown_domain_is_an_error() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Declare {
        name: "x".to_owned(),
        domain: "bogus".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_err());
    assert!(state.session.entries().is_empty());
}

#[test]
fn declare_refuses_a_name_that_is_not_one_variable() {
    let mut state = AppState::new();
    for name in ["2+x", "", "a b", "pi"] {
        let (req, rx) = request(McpRequestKind::Declare {
            name: name.to_owned(),
            domain: "positive".to_owned(),
        });
        apply(&mut state, req);
        let error = text_reply(&rx).expect_err("a refused name");
        assert!(error.contains(name), "{name:?}: {error}");
    }
    assert!(state.session.entries().is_empty());
    assert!(state.session.assumptions().is_empty());
}

#[test]
fn declare_function_appends_a_definition_and_registers_the_name() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::DeclareFunction {
        name: "f".to_owned(),
        params: vec!["x".to_owned(), "y".to_owned()],
        body: "x^2 + y".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    let last = state
        .session
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("an expression entry");
    assert_eq!(print_canonical(&last), "f(x, y) := x^2 + y");
    let call = parse("f(3, 4)", &state.session.parse_context()).expect("parses");
    assert!(
        matches!(&call, Expr::Node(acas_expr::Head::Call(name), _) if name.as_str() == "f"),
        "{call:?}"
    );
}

#[test]
fn declare_function_refuses_a_bad_name_params_or_body() {
    let mut state = AppState::new();
    for (name, params) in [
        ("pi", vec!["x"]),
        ("sin", vec!["x"]),
        ("f", vec![]),
        ("f", vec!["x", "x"]),
    ] {
        let (req, rx) = request(McpRequestKind::DeclareFunction {
            name: name.to_owned(),
            params: params.iter().map(|p| p.to_string()).collect(),
            body: "x".to_owned(),
        });
        apply(&mut state, req);
        assert!(text_reply(&rx).is_err(), "{name} {params:?}");
    }
    let (req, rx) = request(McpRequestKind::DeclareFunction {
        name: "f".to_owned(),
        params: vec!["x".to_owned()],
        body: "x +".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_err());
    assert!(state.session.entries().is_empty());
}

#[test]
fn declare_vector_appends_a_vector_definition() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::DeclareVector {
        name: "v".to_owned(),
        values: vec!["1".to_owned(), "x".to_owned()],
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    let last = state
        .session
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("an expression entry");
    assert_eq!(print_canonical(&last), "v := [1, x]");

    for values in [vec![], vec!["1 +".to_owned()]] {
        let (req, rx) = request(McpRequestKind::DeclareVector {
            name: "w".to_owned(),
            values,
        });
        apply(&mut state, req);
        assert!(text_reply(&rx).is_err());
    }
    assert_eq!(
        state.session.entries().len(),
        1,
        "only the good one was appended"
    );
}

#[test]
fn declare_matrix_appends_a_matrix_definition() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::DeclareMatrix {
        name: "A".to_owned(),
        rows: vec![
            vec!["1".to_owned(), "2".to_owned()],
            vec!["3".to_owned(), "4".to_owned()],
        ],
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    let last = state
        .session
        .entries()
        .last()
        .and_then(|e| e.expr().cloned())
        .expect("an expression entry");
    assert_eq!(print_canonical(&last), "A := [[1, 2], [3, 4]]");

    // Ragged rows, an empty row, a bad cell and a relation as a cell are errors.
    for rows in [
        vec![vec!["1".to_owned()], vec!["1".to_owned(), "2".to_owned()]],
        vec![vec![]],
        vec![vec!["1 +".to_owned()]],
        vec![vec!["x = 1".to_owned()]],
        vec![vec!["x > 0 and y > 0".to_owned()]],
    ] {
        let (req, rx) = request(McpRequestKind::DeclareMatrix {
            name: "B".to_owned(),
            rows,
        });
        apply(&mut state, req);
        assert!(text_reply(&rx).is_err());
    }
    assert_eq!(
        state.session.entries().len(),
        1,
        "only the good one was appended"
    );
}

#[test]
fn save_and_open_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.acas");
    let path_text = path.to_str().expect("utf-8").to_owned();
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "38*42".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Save {
        path: path_text.clone(),
    });
    apply(&mut state, req);
    let line = text_reply(&rx).expect("ok");
    assert!(line.contains("s.acas"), "{line}");
    assert!(path.exists(), "the file was written");
    let (req, rx) = request(McpRequestKind::Reset);
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Open {
        path: path_text.clone(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn save_adopts_the_file_like_save_as() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("adopted.acas");
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "38*42".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    assert!(state.dirty(), "the append made the session dirty");
    let (req, rx) = request(McpRequestKind::Save {
        path: path.to_str().expect("utf-8").to_owned(),
    });
    apply(&mut state, req);
    text_reply(&rx).expect("saved");
    assert_eq!(state.file.as_deref(), Some(path.as_path()));
    assert!(!state.dirty(), "the saved session is clean");
    assert!(state.title().contains("adopted.acas"), "{}", state.title());
}

#[test]
fn a_failed_save_leaves_the_file_and_the_dirty_marker_alone() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-dir").join("s.acas");
    let mut state = state_with_an_entry();
    let file = state.file.clone();
    assert!(state.dirty());
    let (req, rx) = request(McpRequestKind::Save {
        path: missing.to_str().expect("utf-8").to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_err());
    assert_eq!(state.file, file);
    assert!(state.dirty());
}

/// A state with `x` appended and highlighted, a file name and a degree-angle preference.
fn state_with_an_entry() -> AppState {
    let mut state = AppState::new();
    let (prefs, issues) = Preferences::from_toml("[session_defaults]\nangle_unit = \"degree\"\n");
    assert!(issues.is_empty(), "{issues:?}");
    state.prefs = prefs;
    let id = state
        .session
        .append(typed("x"), Some("x".to_owned()), Provenance::Authored);
    state.highlight = Some(id);
    state.file = Some("old.acas".into());
    state
}

#[test]
fn reset_starts_a_new_session_like_the_new_command() {
    let mut state = state_with_an_entry();
    let (req, rx) = request(McpRequestKind::Reset);
    apply(&mut state, req);
    assert!(text_reply(&rx).is_ok());
    assert!(state.session.entries().is_empty());
    assert_eq!(state.session.settings().angle_unit, AngleUnit::Degree);
    assert_eq!(state.highlight, None);
    assert_eq!(state.file, None);
    assert!(!state.dirty(), "the new session is the saved one");
    // The replacement clears the history, so the old entries do not come back.
    let (req, _rx) = request(McpRequestKind::Undo);
    apply(&mut state, req);
    assert!(state.session.entries().is_empty());
    assert!(!state.dirty());
}

#[test]
fn open_installs_the_file_like_the_open_command() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.acas");
    let mut saved = acas_session::Session::new();
    saved.append(typed("y"), Some("y".to_owned()), Provenance::Authored);
    saved.set_plot_view(PlotView {
        x: (5.0, 1.0),
        ..PlotView::default()
    });
    saved.save_to(&path).expect("saved");
    let mut state = state_with_an_entry();
    let (req, rx) = request(McpRequestKind::Open {
        path: path.to_str().expect("utf-8").to_owned(),
    });
    apply(&mut state, req);
    let line = text_reply(&rx).expect("ok");
    assert!(line.contains("plot view reset"), "{line}");
    assert_eq!(state.session.entries().len(), 1);
    assert_eq!(state.file.as_deref(), Some(path.as_path()));
    assert!(!state.dirty(), "the opened session is the saved one");
    assert_eq!(state.highlight, None);
    assert_eq!(*state.session.plot_view(), PlotView::default());
}

#[test]
fn reset_and_open_are_refused_while_a_job_runs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("q.acas");
    acas_session::Session::new().save_to(&path).expect("saved");
    let mut state = AppState::new();
    start_ui_job(&mut state);
    for kind in [
        McpRequestKind::Reset,
        McpRequestKind::Open {
            path: path.to_str().expect("utf-8").to_owned(),
        },
    ] {
        let (req, rx) = request(kind);
        let effects = apply(&mut state, req);
        assert!(effects.is_empty(), "{effects:?}");
        let Err(error) = text_reply(&rx) else {
            panic!("a busy app refuses");
        };
        assert!(error.contains("computing"), "{error}");
        assert_eq!(state.session.entries().len(), 1, "the session is kept");
    }
}

#[test]
fn open_of_a_missing_file_replies_err_and_keeps_the_session() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Open {
        path: "missing.acas".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_err());
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn substitute_appends_the_unsimplified_result() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Substitute {
        expr: "x + 1".to_owned(),
        pairs: vec![("x".to_owned(), "2".to_owned())],
        transient: false,
    });
    apply(&mut state, req);
    let line = text_reply(&rx).expect("ok");
    assert!(line.contains("2 + 1"), "{line}");
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn run_op_builds_the_calculus_node_and_parses_with_the_session() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x^3".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: "#1".to_owned(),
        op: McpOp::Diff {
            var: "x".to_owned(),
            order: 2,
            branch: Branch::Principal,
        },
        command: "derivative".to_owned(),
        time_limit_ms: 60_000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(_, engine_req)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    // #1 resolved through the session, and the Diff node became a Simplify of it.
    assert_eq!(
        engine_req.op,
        EngineOp::Simplify {
            expr: typed("diff(x^3, x, 2)"),
            options: SimplifyOptions::default()
        },
        "{engine_req:?}"
    );
    rx.try_recv().expect_err("no reply before the job answers");
}

#[test]
fn cancel_run_cancels_the_pending_job() {
    let mut state = AppState::new();
    let (req, _rx) = request(McpRequestKind::RunOp {
        expr: "x".to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 60_000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let (req, rx) = request(McpRequestKind::CancelRun);
    let effects = apply(&mut state, req);
    assert_eq!(effects, vec![Effect::CancelEngine(*job)], "{effects:?}");
    assert!(matches!(rx.recv().expect("a reply"), McpReply::Text(Ok(_))));
}

/// Starts a Simplify from the window on a fresh entry and returns its job.
fn start_ui_job(state: &mut AppState) -> acas_commands::JobId {
    let expr = typed("x+x");
    let id = state
        .session
        .append(expr, Some("x+x".to_owned()), Provenance::Authored);
    state.highlight = Some(id);
    let registry = Registry::builtin();
    let mut effects = update(
        state,
        &registry,
        Action::Run(acas_commands::CommandId::new("algebra.simplify")),
    );
    if state.mode == acas_commands::Mode::Form {
        effects = update(
            state,
            &registry,
            Action::Run(acas_commands::CommandId::new("form.submit")),
        );
    }
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    *job
}

fn simplify_request(expr: &str) -> (McpRequest, Receiver<McpReply>) {
    request(McpRequestKind::RunOp {
        expr: expr.to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 60_000,
        order: None,
        transient: false,
    })
}

#[test]
fn run_op_while_a_window_job_runs_is_refused_and_keeps_that_job() {
    let mut state = AppState::new();
    let job = start_ui_job(&mut state);
    let (req, rx) = simplify_request("y");
    let effects = apply(&mut state, req);
    assert!(effects.is_empty(), "{effects:?}");
    let Err(error) = text_reply(&rx) else {
        panic!("the busy app refuses the request");
    };
    assert!(error.contains("computing"), "{error}");
    assert!(state.busy(), "the window job is still pending");
    let cancel = update(
        &mut state,
        &Registry::builtin(),
        Action::Run(acas_commands::CommandId::new("job.cancel")),
    );
    assert_eq!(cancel, vec![Effect::CancelEngine(job)], "{cancel:?}");
}

#[test]
fn a_second_run_op_is_refused_and_the_first_still_gets_its_reply() {
    let mut state = AppState::new();
    let (first, first_rx) = simplify_request("x");
    let effects = apply(&mut state, first);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let (second, second_rx) = simplify_request("y");
    let effects = apply(&mut state, second);
    assert!(effects.is_empty(), "{effects:?}");
    assert!(text_reply(&second_rx).is_err());
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(
            *job,
            Ok(EngineOutput {
                results: vec![int(1)],
                note: None,
                warning: None,
            }),
        ),
    );
    assert!(matches!(
        first_rx.recv().expect("a reply"),
        McpReply::Engine { .. }
    ));
}

#[test]
fn cancel_run_leaves_a_window_job_alone() {
    let mut state = AppState::new();
    let job = start_ui_job(&mut state);
    let (req, rx) = request(McpRequestKind::CancelRun);
    let effects = apply(&mut state, req);
    assert!(effects.is_empty(), "{effects:?}");
    assert!(matches!(rx.recv().expect("a reply"), McpReply::Text(Ok(_))));
    assert!(state.busy(), "the window job is still pending");
    let cancel = update(
        &mut state,
        &Registry::builtin(),
        Action::Run(acas_commands::CommandId::new("job.cancel")),
    );
    assert_eq!(cancel, vec![Effect::CancelEngine(job)], "{cancel:?}");
}

#[test]
fn plot_add_replies_the_curve_index_and_svg_and_adds_the_curve() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x^2".to_owned()],
        transient: false,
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
    });
    apply(&mut state, req);
    match rx.recv().expect("a reply") {
        McpReply::Plot(Ok((curves, svg))) => {
            assert_eq!(curves, vec![1]);
            assert!(svg.contains("<svg"), "{svg}");
            assert!(svg.contains("<path class=\"curve\""), "{svg}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(state.session.curves().len(), 1);
    // Like plotting a typed entry in the window: the expression lands as an authored entry
    // and the curve points at it, so the pane's legend shows `#n: …`.
    assert_eq!(state.session.entries().len(), 1);
    let entry = &state.session.entries()[0];
    assert_eq!(entry.input.as_deref(), Some("x^2"));
    assert_eq!(state.session.curves()[0].source, Some(entry.id));
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x /= 1".to_owned()],
        transient: false,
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
    });
    apply(&mut state, req);
    assert!(matches!(
        rx.recv().expect("a reply"),
        McpReply::Plot(Err(_))
    ));
    assert_eq!(state.session.curves().len(), 1);
    assert_eq!(
        state.session.entries().len(),
        1,
        "a failed plot adds no entry"
    );
}

#[test]
fn plot_add_reveals_the_plot_pane_when_it_is_hidden() {
    let mut state = AppState::new();
    assert_eq!(state.session.pane(), PanePlace::Hidden);
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x^2".to_owned()],
        transient: false,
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
    });
    apply(&mut state, req);
    assert!(matches!(rx.recv().expect("a reply"), McpReply::Plot(Ok(_))));
    // A mirrored window shows the new curve: the pane is not hidden.
    assert_ne!(state.session.pane(), PanePlace::Hidden);
}

#[test]
fn plot_add_with_several_exprs_plots_them_in_one_svg() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x^2".to_owned(), "x^3".to_owned()],
        transient: false,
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
    });
    apply(&mut state, req);
    match rx.recv().expect("a reply") {
        McpReply::Plot(Ok((curves, svg))) => {
            assert_eq!(curves, vec![1, 2]);
            assert_eq!(svg.matches("<path class=\"curve\"").count(), 2, "{svg}");
            assert_eq!(svg.matches("class=\"legend\"").count(), 2, "{svg}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(state.session.curves().len(), 2);
    assert_eq!(state.session.entries().len(), 2);
    // A failure anywhere in the list is the reply and adds nothing: no entry, no curve.
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x".to_owned(), "x /= 1".to_owned()],
        transient: false,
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
    });
    apply(&mut state, req);
    assert!(matches!(
        rx.recv().expect("a reply"),
        McpReply::Plot(Err(_))
    ));
    assert_eq!(state.session.curves().len(), 2);
    assert_eq!(state.session.entries().len(), 2);
}

#[test]
fn plot_add_transient_adds_curves_without_entries() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x^2".to_owned(), "x^3".to_owned()],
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
    });
    apply(&mut state, req);
    match rx.recv().expect("a reply") {
        McpReply::Plot(Ok((curves, svg))) => {
            assert_eq!(curves, vec![1, 2]);
            assert_eq!(svg.matches("<path class=\"curve\"").count(), 2, "{svg}");
        }
        other => panic!("{other:?}"),
    }
    // The curves are there, but no expression landed as an entry and the curves point at none.
    assert_eq!(state.session.curves().len(), 2);
    assert!(state.session.entries().is_empty());
    assert!(state.session.curves().iter().all(|c| c.source.is_none()));
}

#[test]
fn plot_add_set_view_writes_the_session_plot_view() {
    let mut state = AppState::new();
    let before = *state.session.plot_view();
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x^2".to_owned()],
        transient: false,
        set_view: true,
        xmin: Some(-10.0),
        xmax: Some(10.0),
        ymin: Some(-100.0),
        ymax: Some(200.0),
        width: None,
        height: None,
        t_min: None,
        t_max: None,
        points: None,
    });
    apply(&mut state, req);
    assert!(matches!(rx.recv().expect("a reply"), McpReply::Plot(Ok(_))));
    let view = state.session.plot_view();
    assert_eq!(view.x, (-10.0, 10.0), "{view:?}");
    assert_eq!(view.y, (-100.0, 200.0), "{view:?}");
    // The pane options are kept, only the region changes.
    assert_eq!(view.lock_aspect, before.lock_aspect);
    assert_eq!(view.grid, before.grid);
    // Without set_view the session's view is untouched.
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x^3".to_owned()],
        transient: false,
        set_view: false,
        xmin: Some(0.0),
        xmax: Some(1.0),
        ymin: Some(0.0),
        ymax: Some(1.0),
        width: None,
        height: None,
        t_min: None,
        t_max: None,
        points: None,
    });
    apply(&mut state, req);
    assert!(matches!(rx.recv().expect("a reply"), McpReply::Plot(Ok(_))));
    assert_eq!(state.session.plot_view().x, (-10.0, 10.0));
}

/// A plot request for `x^2` with the given view bounds (`xmin`, `xmax`, `ymin`, `ymax`) and picture size.
fn plot_with(
    bounds: [Option<f64>; 4],
    size: (Option<u32>, Option<u32>),
    set_view: bool,
) -> McpRequestKind {
    McpRequestKind::PlotAdd {
        exprs: vec!["x^2".to_owned()],
        transient: false,
        set_view,
        xmin: bounds[0],
        xmax: bounds[1],
        ymin: bounds[2],
        ymax: bounds[3],
        width: size.0,
        height: size.1,
        t_min: None,
        t_max: None,
        points: None,
    }
}

#[test]
fn plot_add_refuses_an_unusable_view_or_size_and_changes_nothing() {
    let nan = f64::NAN;
    let inf = f64::INFINITY;
    let cases = [
        ([Some(5.0), Some(-5.0), None, None], (None, None)),
        ([Some(1.0), Some(1.0), None, None], (None, None)),
        ([None, None, Some(nan), Some(1.0)], (None, None)),
        ([None, Some(inf), None, None], (None, None)),
        ([None, None, None, None], (Some(0), None)),
        ([None, None, None, None], (None, Some(5000))),
        ([None, None, None, None], (Some(u32::MAX), None)),
    ];
    for (bounds, size) in cases {
        for set_view in [false, true] {
            let mut state = AppState::new();
            let before = *state.session.plot_view();
            let (req, rx) = request(plot_with(bounds, size, set_view));
            apply(&mut state, req);
            assert!(
                matches!(rx.recv().expect("a reply"), McpReply::Plot(Err(_))),
                "{bounds:?} {size:?} set_view={set_view}"
            );
            assert!(state.session.entries().is_empty(), "{bounds:?} {size:?}");
            assert_eq!(*state.session.plot_view(), before, "{bounds:?} {size:?}");
        }
    }
}

#[test]
fn plot_add_accepts_the_largest_picture() {
    let mut state = AppState::new();
    let (req, rx) = request(plot_with(
        [None, None, None, None],
        (Some(4096), Some(1)),
        false,
    ));
    apply(&mut state, req);
    assert!(matches!(rx.recv().expect("a reply"), McpReply::Plot(Ok(_))));
}

#[test]
fn undo_removes_the_last_entry_and_replies_the_new_entries_list() {
    let mut state = AppState::new();
    for text in ["x", "y"] {
        let (req, rx) = request(McpRequestKind::Append {
            text: text.to_owned(),
        });
        apply(&mut state, req);
        rx.recv().expect("a reply");
    }
    let (req, rx) = request(McpRequestKind::Undo);
    apply(&mut state, req);
    let list = text_reply(&rx).expect("ok");
    assert_eq!(state.session.entries().len(), 1);
    assert!(list.contains("#1"), "{list}");
    assert!(!list.contains("#2"), "{list}");
}

#[test]
fn undo_without_a_change_is_a_normal_success() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Undo);
    apply(&mut state, req);
    assert_eq!(text_reply(&rx).expect("ok"), "nothing to undo");
    let (req, rx) = request(McpRequestKind::Redo);
    apply(&mut state, req);
    assert_eq!(text_reply(&rx).expect("ok"), "nothing to redo");
}

#[test]
fn redo_reapplies_the_undone_entry() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x^2".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Undo);
    apply(&mut state, req);
    rx.recv().expect("a reply");
    assert!(state.session.entries().is_empty());
    let (req, rx) = request(McpRequestKind::Redo);
    apply(&mut state, req);
    let list = text_reply(&rx).expect("ok");
    assert_eq!(state.session.entries().len(), 1);
    assert!(list.contains("#1"), "{list}");
    assert!(list.contains("x^2"), "{list}");
}

#[test]
fn screenshot_plot_replies_a_1200x800_png_of_the_session_curves() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::PlotAdd {
        exprs: vec!["x^2".to_owned()],
        transient: false,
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
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::Screenshot {
        target: "plot".to_owned(),
    });
    apply(&mut state, req);
    match rx.recv().expect("a reply") {
        McpReply::Image(png) => {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "the PNG magic bytes");
            assert_eq!(&png[12..16], b"IHDR", "the first chunk is IHDR");
            assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 1200);
            assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 800);
        }
        other => panic!("expected an image reply, got {other:?}"),
    }
}

#[test]
fn screenshot_window_or_entries_is_an_error_without_a_window() {
    let mut state = AppState::new();
    for target in ["window", "entries"] {
        let (req, rx) = request(McpRequestKind::Screenshot {
            target: target.to_owned(),
        });
        apply(&mut state, req);
        let err = text_reply(&rx);
        assert!(err.is_err(), "{target} is an error headless: {err:?}");
    }
}

#[test]
fn screenshot_unknown_target_is_an_error() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Screenshot {
        target: "menu".to_owned(),
    });
    apply(&mut state, req);
    assert!(text_reply(&rx).is_err());
}

// ---- parametric curves, points, families and Discrete mode ----

/// A plot request for `exprs` with the default view and the given parameter range and point
/// count.
fn plot_exprs(
    exprs: &[&str],
    range: (Option<&str>, Option<&str>),
    points: Option<u32>,
    transient: bool,
) -> McpRequestKind {
    McpRequestKind::PlotAdd {
        exprs: exprs.iter().map(|text| (*text).to_owned()).collect(),
        xmin: None,
        xmax: None,
        ymin: None,
        ymax: None,
        width: None,
        height: None,
        transient,
        set_view: false,
        t_min: range.0.map(str::to_owned),
        t_max: range.1.map(str::to_owned),
        points,
    }
}

/// The reply of plotting `kind` on `state`: the curve numbers and the SVG, or the error.
fn plotted(state: &mut AppState, kind: McpRequestKind) -> Result<(Vec<usize>, String), String> {
    let (req, rx) = request(kind);
    apply(state, req);
    match rx.recv().expect("a reply") {
        McpReply::Plot(reply) => reply,
        other => panic!("{other:?}"),
    }
}

#[test]
fn plot_add_draws_a_parametric_curve_over_the_default_range() {
    let mut state = AppState::new();
    let (curves, svg) = plotted(
        &mut state,
        plot_exprs(&["[cos(t), sin(t)]"], (None, None), None, false),
    )
    .expect("plots");
    assert_eq!(curves, vec![1]);
    assert_eq!(svg.matches("<path class=\"curve\"").count(), 1, "{svg}");
    let curve = &state.session.curves()[0];
    assert_eq!(curve.range, None, "the default range is not stored");
    assert_eq!(curve.discrete, None);
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn plot_add_keeps_the_typed_parameter_range() {
    let mut state = AppState::new();
    plotted(
        &mut state,
        plot_exprs(&["[x, sin(x)]"], (Some("-1.57"), Some("2 pi")), None, false),
    )
    .expect("plots");
    assert_eq!(
        state.session.curves()[0].range,
        Some((typed("-1.57"), typed("2 pi")))
    );
}

#[test]
fn plot_add_a_discrete_curve_is_dots() {
    let mut state = AppState::new();
    let (curves, svg) = plotted(
        &mut state,
        plot_exprs(
            &["[cos(x deg), sin(x deg)]"],
            (Some("0"), Some("360")),
            Some(13),
            false,
        ),
    )
    .expect("plots");
    assert_eq!(curves, vec![1]);
    assert_eq!(svg.matches("class=\"dot\"").count(), 13, "{svg}");
    assert_eq!(svg.matches("<path class=\"curve\"").count(), 0, "{svg}");
    assert_eq!(state.session.curves()[0].discrete, Some(13));
}

#[test]
fn plot_add_a_family_adds_one_curve_per_element_and_one_entry() {
    let mut state = AppState::new();
    let (curves, svg) = plotted(
        &mut state,
        plot_exprs(
            &["vector(x^2 - b*x + 1, b, -3, 3, 0.5)"],
            (None, None),
            None,
            false,
        ),
    )
    .expect("plots");
    assert_eq!(curves, (1..=13).collect::<Vec<_>>());
    assert_eq!(svg.matches("<path class=\"curve\"").count(), 13, "{svg}");
    assert_eq!(
        state.session.entries().len(),
        1,
        "one authored entry for the typed text"
    );
    let id = state.session.entries()[0].id;
    assert!(
        state
            .session
            .curves()
            .iter()
            .all(|curve| curve.source == Some(id))
    );
}

#[test]
fn plot_add_a_transient_family_adds_no_entry() {
    let mut state = AppState::new();
    let (curves, _) = plotted(
        &mut state,
        plot_exprs(&["[x, x^2, x^3]"], (None, None), None, true),
    )
    .expect("plots");
    assert_eq!(curves, vec![1, 2, 3]);
    assert!(state.session.entries().is_empty());
    assert!(
        state
            .session
            .curves()
            .iter()
            .all(|curve| curve.source.is_none())
    );
}

#[test]
fn plot_add_points_are_dots() {
    let mut state = AppState::new();
    let (curves, svg) = plotted(
        &mut state,
        plot_exprs(&["[[2, 3], [-1, 1]]"], (None, None), None, false),
    )
    .expect("plots");
    assert_eq!(curves, vec![1]);
    assert_eq!(svg.matches("class=\"dot\"").count(), 2, "{svg}");
    let (_, svg) = plotted(
        &mut state,
        plot_exprs(&["[2, 3]"], (None, None), None, false),
    )
    .expect("plots");
    assert_eq!(svg.matches("class=\"dot\"").count(), 1, "{svg}");
}

#[test]
fn plot_add_mixes_ordinary_and_parametric_expressions() {
    let mut state = AppState::new();
    let (curves, _) = plotted(
        &mut state,
        plot_exprs(
            &["x^2", "[cos(t), sin(t)]"],
            (Some("0"), Some("pi")),
            None,
            false,
        ),
    )
    .expect("plots");
    assert_eq!(curves, vec![1, 2]);
    assert_eq!(
        state.session.curves()[0].range,
        None,
        "an explicit curve has no range"
    );
    assert!(state.session.curves()[1].range.is_some());
}

#[test]
fn plot_add_ignores_the_range_and_points_for_an_ordinary_curve() {
    let mut state = AppState::new();
    plotted(
        &mut state,
        plot_exprs(&["x^2"], (Some("0"), Some("1")), Some(5), false),
    )
    .expect("plots");
    let curve = &state.session.curves()[0];
    assert_eq!((curve.range.clone(), curve.discrete), (None, None));
}

#[test]
fn plot_add_refuses_a_bad_range_or_count_and_changes_nothing() {
    let cases = [
        (Some("pi"), Some("0"), None),
        (Some("1"), Some("1"), None),
        (Some("x"), Some("1"), None),
        (Some("0"), Some("zoo"), None),
        (Some("0"), Some("1"), Some(1)),
        (Some("0"), Some("1"), Some(10_001)),
        (Some("not an expression ("), Some("1"), None),
    ];
    for (min, max, points) in cases {
        let mut state = AppState::new();
        let reply = plotted(
            &mut state,
            plot_exprs(&["[cos(t), sin(t)]"], (min, max), points, false),
        );
        assert!(reply.is_err(), "{min:?} {max:?} {points:?}");
        assert!(
            state.session.curves().is_empty(),
            "{min:?} {max:?} {points:?}"
        );
        assert!(
            state.session.entries().is_empty(),
            "{min:?} {max:?} {points:?}"
        );
    }
}

#[test]
fn plot_add_a_failure_anywhere_adds_nothing() {
    let mut state = AppState::new();
    for exprs in [
        vec!["x^2", "vector(x^k, k, 1, 101)"],
        vec!["x^2", "vector(x^k, k, 1, n)"],
        vec!["x^2", "[x, y]"],
        vec!["x^2", "iterates(cos(x), x, 0.3, 4)"],
    ] {
        assert!(
            plotted(&mut state, plot_exprs(&exprs, (None, None), None, false)).is_err(),
            "{exprs:?}"
        );
    }
    assert!(state.session.curves().is_empty());
    assert!(state.session.entries().is_empty());
}

#[test]
fn a_family_added_in_one_call_is_one_undo_step() {
    let mut state = AppState::new();
    plotted(
        &mut state,
        plot_exprs(&["[x, x^2, x^3]"], (None, None), None, true),
    )
    .expect("plots");
    assert_eq!(state.session.curves().len(), 3);
    assert!(state.session.undo());
    assert!(state.session.curves().is_empty());
}

#[test]
fn the_plot_screenshot_honours_the_range_and_the_discrete_count() {
    let png = |points: Option<u32>| {
        let mut state = AppState::new();
        plotted(
            &mut state,
            plot_exprs(&["[t, 0]"], (Some("-5"), Some("5")), points, false),
        )
        .expect("plots");
        let (req, rx) = request(McpRequestKind::Screenshot {
            target: "plot".to_owned(),
        });
        apply(&mut state, req);
        match rx.recv().expect("a reply") {
            McpReply::Image(bytes) => bytes,
            other => panic!("{other:?}"),
        }
    };
    let line = png(None);
    let dots = png(Some(3));
    assert_eq!(&dots[..4], b"\x89PNG");
    assert_ne!(line, dots, "three dots are not a line");
}

#[test]
fn run_op_simplify_carries_the_trigonometry_choice_into_the_engine_options() {
    let options_of = |trig: TrigMode| {
        let mut state = AppState::new();
        let (req, _rx) = request(McpRequestKind::RunOp {
            expr: "sin(2x)".to_owned(),
            op: McpOp::Simplify {
                options: SimplifyOptions {
                    trig,
                    ..SimplifyOptions::default()
                },
            },
            command: "simplify".to_owned(),
            time_limit_ms: 5000,
            order: None,
            transient: false,
        });
        let effects = apply(&mut state, req);
        let [Effect::RunEngine(_, engine_req)] = effects.as_slice() else {
            panic!("{effects:?}");
        };
        engine_req.op.clone()
    };
    for trig in [TrigMode::Auto, TrigMode::Collect, TrigMode::Expand] {
        assert_eq!(
            options_of(trig),
            EngineOp::Simplify {
                expr: typed("sin(2x)"),
                options: SimplifyOptions {
                    trig,
                    ..SimplifyOptions::default()
                },
            },
            "{trig:?}"
        );
    }
}

/// The engine operation that `op` on `expr` starts in a fresh session.
fn engine_op_of(expr: &str, op: McpOp) -> EngineOp {
    let mut state = AppState::new();
    let (req, _rx) = request(McpRequestKind::RunOp {
        expr: expr.to_owned(),
        op,
        command: "run".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(_, engine_req)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    engine_req.op.clone()
}

#[test]
fn run_op_simplify_carries_the_whole_options_value_into_the_engine() {
    for trig in [TrigMode::Auto, TrigMode::Expand] {
        for log in [LogMode::Auto, LogMode::Expand, LogMode::Collect] {
            for branch in [Branch::Principal, Branch::Real, Branch::Any] {
                let options = SimplifyOptions { trig, log, branch };
                assert_eq!(
                    engine_op_of("(-8)^(1/3)", McpOp::Simplify { options }),
                    EngineOp::Simplify {
                        expr: typed("(-8)^(1/3)"),
                        options,
                    },
                    "{options:?}"
                );
            }
        }
    }
}

/// A calculus operation as a function of its branch.
type CalculusOp = Box<dyn Fn(Branch) -> McpOp>;

#[test]
fn run_op_calculus_ops_simplify_the_built_node_with_the_given_branch() {
    // Each calculus operation as (expression, the op for a branch).
    let ops: Vec<(&str, CalculusOp)> = vec![
        (
            "x^3",
            Box::new(|branch| McpOp::Diff {
                var: "x".to_owned(),
                order: 1,
                branch,
            }),
        ),
        (
            "x^2",
            Box::new(|branch| McpOp::Integrate {
                var: "x".to_owned(),
                lower: None,
                upper: None,
                branch,
            }),
        ),
        (
            "x^2",
            Box::new(|branch| McpOp::Integrate {
                var: "x".to_owned(),
                lower: Some("0".to_owned()),
                upper: Some("1".to_owned()),
                branch,
            }),
        ),
        (
            "k",
            Box::new(|branch| McpOp::Sum {
                var: "k".to_owned(),
                lower: Some("1".to_owned()),
                upper: Some("3".to_owned()),
                branch,
            }),
        ),
        (
            "k",
            Box::new(|branch| McpOp::Product {
                var: "k".to_owned(),
                lower: Some("1".to_owned()),
                upper: Some("3".to_owned()),
                branch,
            }),
        ),
        (
            "sin(x)/x",
            Box::new(|branch| McpOp::Limit {
                var: "x".to_owned(),
                at: "0".to_owned(),
                side: None,
                branch,
            }),
        ),
        (
            "sin(x)",
            Box::new(|branch| McpOp::Taylor {
                var: "x".to_owned(),
                at: "0".to_owned(),
                degree: 3,
                branch,
            }),
        ),
    ];
    for (expr, op) in &ops {
        for branch in [Branch::Principal, Branch::Real, Branch::Any] {
            let EngineOp::Simplify { options, .. } = engine_op_of(expr, op(branch)) else {
                panic!("a calculus op runs as a Simplify: {expr}");
            };
            assert_eq!(
                options,
                SimplifyOptions {
                    branch,
                    ..SimplifyOptions::default()
                },
                "{expr} with {branch:?}"
            );
        }
    }
}

/// Starts a transient (or not) Simplify of `expr` and answers the job with the result `5`.
fn answered_simplify(state: &mut AppState, expr: &str, transient: bool) -> (EngineOp, McpReply) {
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: expr.to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient,
    });
    let effects = apply(state, req);
    let [Effect::RunEngine(job, engine_req)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    let op = engine_req.op.clone();
    let response = Ok(EngineOutput {
        results: vec![int(5)],
        note: None,
        warning: None,
    });
    let effects = update(
        state,
        &Registry::builtin(),
        Action::EngineDone(*job, response),
    );
    assert!(effects.is_empty(), "{effects:?}");
    (op, rx.recv().expect("a reply"))
}

#[test]
fn a_transient_run_replies_like_any_run_but_appends_no_entry() {
    let mut state = AppState::new();
    let (_, reply) = answered_simplify(&mut state, "2x+3x", true);
    let McpReply::Engine {
        response, entry, ..
    } = &reply
    else {
        panic!("{reply:?}");
    };
    assert_eq!(
        *response,
        Ok(EngineOutput {
            results: vec![int(5)],
            note: None,
            warning: None,
        })
    );
    assert_eq!(*entry, None, "no entry landed: {reply:?}");
    assert!(state.session.entries().is_empty());
}

#[test]
fn a_run_after_a_transient_one_still_lands_as_the_first_entry() {
    let mut state = AppState::new();
    answered_simplify(&mut state, "2x+3x", true);
    let (_, reply) = answered_simplify(&mut state, "x+x", false);
    let McpReply::Engine { entry, .. } = &reply else {
        panic!("{reply:?}");
    };
    assert_eq!(*entry, Some(1), "{reply:?}");
    assert_eq!(state.session.entries().len(), 1);
}

#[test]
fn a_transient_run_still_resolves_entry_references() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x^2".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (op, _) = answered_simplify(&mut state, "#1 + 1", true);
    assert_eq!(
        op,
        EngineOp::Simplify {
            expr: typed("x^2 + 1"),
            options: SimplifyOptions::default()
        }
    );
    assert_eq!(state.session.entries().len(), 1, "only the typed entry");
}

#[test]
fn a_transient_run_that_fails_replies_the_error_and_appends_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: "x".to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: true,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(*job, Err(EngineError::Timeout)),
    );
    let reply = rx.recv().expect("a reply");
    assert!(
        matches!(
            &reply,
            McpReply::Engine {
                response: Err(EngineError::Timeout),
                entry: None,
                ..
            }
        ),
        "{reply:?}"
    );
    assert!(state.session.entries().is_empty());
}

#[test]
fn a_transient_substitute_replies_the_result_text_and_appends_nothing() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Substitute {
        expr: "x + 1".to_owned(),
        pairs: vec![("x".to_owned(), "2".to_owned())],
        transient: true,
    });
    apply(&mut state, req);
    assert_eq!(text_reply(&rx), Ok("2 + 1".to_owned()));
    assert!(state.session.entries().is_empty());
}

#[test]
fn reevaluating_an_entry_made_by_an_mcp_tool_says_why_it_cannot() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::Append {
        text: "x^2".to_owned(),
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    let (req, rx) = request(McpRequestKind::RunOp {
        expr: "#1 + 1".to_owned(),
        op: McpOp::Simplify {
            options: SimplifyOptions::default(),
        },
        command: "simplify".to_owned(),
        time_limit_ms: 5000,
        order: None,
        transient: false,
    });
    let effects = apply(&mut state, req);
    let [Effect::RunEngine(job, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    update(
        &mut state,
        &Registry::builtin(),
        Action::EngineDone(
            *job,
            Ok(EngineOutput {
                results: vec![int(2)],
                note: None,
                warning: None,
            }),
        ),
    );
    rx.recv().expect("a reply");
    assert_eq!(state.session.entries().len(), 2);
    let made = state.session.entries()[1].id;
    state.highlight = Some(made);
    let effects = update(
        &mut state,
        &Registry::builtin(),
        Action::Run(acas_commands::CommandId::new("entry.reevaluate")),
    );
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(state.session.entries().len(), 2, "nothing appended");
    assert_eq!(state.highlight, Some(made), "the highlight stays");
    assert_eq!(
        state.status_text(&Registry::builtin()),
        "Reevaluate: simplify cannot be re-run"
    );
}

// ---------------------------------------------------------------- the library

/// The text reply of a `library` request.
fn library_reply(state: &mut AppState, topic: Option<&str>) -> Result<String, String> {
    let (request, rx) = request(McpRequestKind::Library {
        topic: topic.map(str::to_owned),
    });
    let effects = update(state, &Registry::builtin(), Action::Mcp(request));
    assert!(effects.is_empty(), "{effects:?}");
    match rx.try_recv().expect("an immediate reply") {
        McpReply::Text(text) => text,
        other => panic!("a text reply expected, got {other:?}"),
    }
}

#[test]
fn library_without_a_topic_lists_the_topics_and_loads_nothing() {
    let mut state = AppState::new();
    let text = library_reply(&mut state, None).expect("a list");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 31);
    assert!(
        lines.contains(
            &"triangles — Geometry ▸ Triangles: hypotenuse, side_cosines, angle_cosines, \
              side_sines, angle_sines, heron, area_triangle, inradius, circumradius"
        ),
        "{text}"
    );
    assert!(state.session.entries().is_empty());
}

#[test]
fn library_loads_a_topic_and_replies_one_line_per_definition() {
    let mut state = AppState::new();
    let text = library_reply(&mut state, Some("triangles")).expect("loads");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 9, "{text}");
    assert_eq!(
        lines[0],
        "#3: hypotenuse(a, b) — The hypotenuse of a right triangle with the legs a and b."
    );
    assert!(state.session.definitions().get("heron").is_some());
    let again = library_reply(&mut state, Some("triangles")).expect("loads");
    assert_eq!(
        again,
        "already in the session: hypotenuse, side_cosines, angle_cosines, side_sines, \
         angle_sines, heron, area_triangle, inradius, circumradius"
    );
}

#[test]
fn library_adds_what_is_missing_and_names_the_rest() {
    let mut state = AppState::new();
    let definition = "hypotenuse(a, b) := sqrt(a^2 + b^2)";
    let expr = acas_expr::parse_canonical(definition).expect("parses");
    state.session.append(expr, None, Provenance::Authored);
    let text = library_reply(&mut state, Some("triangles")).expect("loads");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 9, "{text}");
    assert!(
        lines[0].starts_with("#4: side_cosines(a, b, theta) — "),
        "{text}"
    );
    assert_eq!(lines[8], "already in the session: hypotenuse");
}

// ---------------------------------------------------------------- what is stored loads again

/// Saves the session, loads it back and checks that every entry reads as it is stored.
fn assert_reloads(state: &AppState) {
    let text = state.session.to_json().expect("saves");
    let loaded = acas_session::Session::from_json(&text).expect("loads");
    let exprs = |session: &acas_session::Session| -> Vec<Option<Expr>> {
        session
            .entries()
            .iter()
            .map(|entry| entry.expr().cloned())
            .collect()
    };
    assert_eq!(exprs(&loaded), exprs(&state.session));
}

fn substitute_one(
    state: &mut AppState,
    expr: &str,
    from: &str,
    to: &str,
    transient: bool,
) -> Result<String, String> {
    let (req, rx) = request(McpRequestKind::Substitute {
        expr: expr.to_owned(),
        pairs: vec![(from.to_owned(), to.to_owned())],
        transient,
    });
    apply(state, req);
    text_reply(&rx)
}

#[test]
fn substitute_refuses_a_result_that_typing_refuses() {
    let relation = "a relation cannot be used here";
    let target = "the left side of `:=` must be";
    for (expr, from, to, message) in [
        ("max(y, 1)", "y", "x = 1", relation),
        ("x := 3", "x", "2", target),
        ("f(x) := x^2", "x", "2", target),
    ] {
        for transient in [false, true] {
            let mut state = AppState::new();
            let error = substitute_one(&mut state, expr, from, to, transient)
                .expect_err("the result is refused");
            assert!(error.contains(message), "{expr}: {error}");
            assert!(state.session.entries().is_empty(), "{expr}");
        }
    }
}

#[test]
fn substitute_of_an_equation_gives_what_typing_gives() {
    for transient in [false, true] {
        let mut state = AppState::new();
        let line = substitute_one(&mut state, "y + 1", "y", "x = 1", transient).expect("ok");
        assert!(line.contains("x + 1 = 1 + 1"), "{line}");
        assert_reloads(&state);
    }
}

#[test]
fn substitute_keeps_a_relation_inside_a_list() {
    let mut state = AppState::new();
    let line = substitute_one(&mut state, "[y, y]", "y", "[x = 1]", false).expect("ok");
    assert!(line.contains("[[x = 1], [x = 1]]"), "{line}");
    assert_reloads(&state);
}

#[test]
fn a_matrix_declared_with_a_relation_cell_reloads_as_stored() {
    let mut state = AppState::new();
    let (req, rx) = request(McpRequestKind::DeclareMatrix {
        name: "A".to_owned(),
        rows: vec![vec!["x = 1".to_owned()]],
    });
    apply(&mut state, req);
    rx.recv().expect("a reply");
    assert_reloads(&state);
}

#[test]
fn a_calculus_request_on_an_equation_is_refused_as_typing_is() {
    let var = || "x".to_owned();
    let bound = |text: &str| Some(text.to_owned());
    let ops = [
        McpOp::Diff {
            var: var(),
            order: 1,
            branch: Branch::Principal,
        },
        McpOp::Integrate {
            var: var(),
            lower: None,
            upper: None,
            branch: Branch::Principal,
        },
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
            at: "0".to_owned(),
            side: None,
            branch: Branch::Principal,
        },
        McpOp::Taylor {
            var: var(),
            at: "0".to_owned(),
            degree: 2,
            branch: Branch::Principal,
        },
    ];
    for op in ops {
        let mut state = AppState::new();
        let (req, rx) = request(McpRequestKind::RunOp {
            expr: "y = x^2".to_owned(),
            op: op.clone(),
            command: "calculus".to_owned(),
            time_limit_ms: 60_000,
            order: None,
            transient: false,
        });
        let effects = apply(&mut state, req);
        assert!(effects.is_empty(), "{op:?}: {effects:?}");
        let error = text_reply(&rx).expect_err("refused");
        assert!(error.contains("a relation cannot be used here"), "{error}");
        assert!(state.session.entries().is_empty(), "{op:?}");
        assert!(!state.busy(), "{op:?}");
    }
}
