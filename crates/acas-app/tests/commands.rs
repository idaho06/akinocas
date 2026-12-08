//! Keys through the registry (implementation-plan P5.6; ADR 0017, ADR 0026): the egui adapter
//! feeds each event to the key machine, runs the command through `update()` and the engine jobs
//! through the runner. Headless with `egui_kittest` and a scripted `FakeEngine`, plus one smoke
//! test with the symplex engine. The app logic itself is tested in `acas-commands`; these prove
//! the wiring.

mod common;
use common::*;

use acas_app::app::AkinoApp;
use acas_commands::{DEFAULT_TIME_LIMIT_MS, Mode};
use acas_engine::{
    EngineError, EngineOp, EngineOutput, EnvDef, FactorAmount, FakeEngine, SimplifyOptions,
};
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_expr::{Expr, Head, Name};
use acas_session::{ArgValue, Provenance, SessionSettings};
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;

/// An app whose engine gives these results (no notes), in order.
fn app(responses: Vec<Result<Vec<Expr>, EngineError>>) -> App<FakeEngine> {
    let responses = responses.into_iter().map(|r| {
        r.map(|results| EngineOutput {
            results,
            note: None,
        })
    });
    harness(AkinoApp::with_engine(FakeEngine::with_responses(responses)).expect("app"))
}

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

/// The operations the engine was asked for.
fn ops(h: &App<FakeEngine>) -> Vec<EngineOp> {
    h.state().requests().iter().map(|r| r.op.clone()).collect()
}

fn entries(h: &App<FakeEngine>) -> usize {
    h.state().session().entries().len()
}

// ---------------------------------------------------------------- Simplify

#[test]
fn s_simplifies_the_highlighted_entry_into_a_new_one() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    author(&mut h, "x+x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert_eq!(
        ops(&h),
        [EngineOp::Simplify {
            expr: typed("x+x"),
            options: SimplifyOptions::default()
        }]
    );
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].expr(), Some(&typed("2x")));
    assert_eq!(entries[1].input, None, "a result has no typed input");
    assert_eq!(
        entries[1].provenance,
        Provenance::Command {
            command: "algebra.simplify".into(),
            inputs: vec![entries[0].id],
            selection: None,
            args: [("branch", "Principal"), ("log", "Auto"), ("trig", "Auto"),]
                .into_iter()
                .map(|(k, v)| (k.to_string(), ArgValue::Text(v.to_string())))
                .collect(),
            settings: SessionSettings::default(),
        }
    );
    assert_eq!(
        h.state().highlighted(),
        Some(2),
        "the result is highlighted"
    );
}

#[test]
fn requests_carry_the_time_limit_and_the_session_s_definitions() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    author(&mut h, "a := 2");
    author(&mut h, "a*x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    let requests = h.state().requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].time_limit_ms, DEFAULT_TIME_LIMIT_MS);
    assert_eq!(
        requests[0].env.defs,
        [EnvDef {
            target: sym("a"),
            value: int(2)
        }]
    );
}

#[test]
fn s_works_on_the_highlighted_entry_not_the_last() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    author(&mut h, "x+x");
    author(&mut h, "y");
    press(&mut h, Key::ArrowUp);
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert_eq!(ops(&h)[0].expr(), &typed("x+x"));
    assert_eq!(entries(&h), 3);
    assert_eq!(h.state().highlighted(), Some(3));
    assert_eq!(h.state().status_text(), "Simplify(#1)");
}

#[test]
fn the_status_line_shows_the_highlighted_entry_s_origin() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    h.run();
    assert_eq!(h.state().status_text(), "", "nothing highlighted");
    author(&mut h, "x+x");
    assert_eq!(h.state().status_text(), "typed");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert_eq!(h.state().status_text(), "Simplify(#1)");
    assert!(
        h.query_by_label("Simplify(#1)").is_some(),
        "shown on screen"
    );
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().status_text(), "typed");
}

#[test]
fn an_engine_error_appends_nothing_and_shows_in_the_status_line() {
    let mut h = app(vec![Err(EngineError::Unsupported("no rule".into()))]);
    author(&mut h, "x+x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert_eq!(entries(&h), 1);
    assert_eq!(h.state().highlighted(), Some(1));
    assert_eq!(
        h.state().status_text(),
        "Simplify(#1): unsupported: no rule"
    );
    assert!(h.query_by_label_contains("unsupported: no rule").is_some());
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().status_text(), "typed", "the next key clears it");
}

#[test]
fn an_empty_answer_says_so() {
    let mut h = app(vec![Ok(vec![])]);
    author(&mut h, "x+x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert_eq!(entries(&h), 1);
    assert_eq!(
        h.state().status_text(),
        "Simplify(#1): the engine gave no result"
    );
}

#[test]
fn s_with_no_entries_asks_the_engine_nothing() {
    let mut h = app(vec![]);
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert!(ops(&h).is_empty());
    assert_eq!(entries(&h), 0);
    assert_eq!(h.state().status_text(), "Simplify: no entry highlighted");
}

#[test]
fn s_in_the_author_line_is_text() {
    let mut h = app(vec![]);
    author(&mut h, "x");
    letter(&mut h, 'a');
    letter(&mut h, 's');
    assert!(ops(&h).is_empty());
    assert_eq!(h.state().author_text(), "s");
    assert_eq!(h.state().mode(), Mode::Author);
}

// ---------------------------------------------------------------- the other keys

#[test]
fn e_f_x_k_and_l_send_their_operations_with_the_defaults() {
    let mut h = app(vec![
        Ok(vec![typed("x^2 = 4")]),
        Ok(vec![typed("x^2 = 4")]),
        Ok(vec![typed("x^2 = 4")]),
        Ok(vec![typed("x^2 = 4")]),
        Ok(vec![typed("x = 2")]),
    ]);
    author(&mut h, "x^2 = 4");
    for c in ['e', 'f', 'x', 'k', 'l'] {
        press(&mut h, Key::Home);
        letter(&mut h, c);
        press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    }
    let e = typed("x^2 = 4");
    assert_eq!(
        ops(&h),
        [
            EngineOp::Expand {
                expr: e.clone(),
                vars: vec![]
            },
            EngineOp::Factor {
                expr: e.clone(),
                amount: FactorAmount::Rational,
                vars: vec![]
            },
            EngineOp::Approximate {
                expr: e.clone(),
                digits: 6
            },
            EngineOp::Check(e.clone()),
            EngineOp::Solve {
                expr: e,
                vars: vec![Name::new("x")]
            },
        ]
    );
}

#[test]
fn c_then_d_differentiates_without_the_engine() {
    let mut h = app(vec![]);
    author(&mut h, "x^2");
    letter(&mut h, 'c');
    assert_eq!(entries(&h), 1, "C alone waits for the next key");
    letter(&mut h, 'd');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert!(ops(&h).is_empty());
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[1].expr(),
        Some(&node(Head::Diff, vec![typed("x^2"), sym("x"), int(1)]))
    );
    assert_eq!(h.state().status_text(), "Differentiate(#1)");
}

#[test]
fn escape_cancels_a_prefix() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    author(&mut h, "x+x");
    letter(&mut h, 'c');
    press(&mut h, Key::Escape);
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    assert!(matches!(ops(&h).as_slice(), [EngineOp::Simplify { .. }]));
}

#[test]
fn delete_undo_and_redo() {
    let mut h = app(vec![]);
    author(&mut h, "x");
    author(&mut h, "y");
    press(&mut h, Key::Delete);
    assert_eq!(entries(&h), 1);
    press_mods(&mut h, Key::Z, Modifiers::CTRL);
    assert_eq!(entries(&h), 2);
    press_mods(&mut h, Key::Y, Modifiers::CTRL);
    assert_eq!(entries(&h), 1);
}

#[test]
fn ctrl_enter_on_the_author_line_accepts_and_simplifies() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    letter(&mut h, 'a');
    type_text(&mut h, "x+x");
    press_mods(&mut h, Key::Enter, Modifiers::CTRL);
    assert_eq!(entries(&h), 2);
    assert_eq!(h.state().mode(), Mode::Home);
    assert_eq!(h.state().status_text(), "Simplify(#1)");
}

#[test]
fn a_trailing_equals_stores_the_value() {
    let mut h = app(vec![Ok(vec![int(1596)])]);
    author(&mut h, "38*42 =");
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].expr(), Some(&eq(typed("38*42"), int(1596))));
}

#[test]
fn f1_opens_the_help_and_esc_closes_it() {
    // P9.1a: F1 was a later-phase command until the help pane came.
    let mut h = app(vec![]);
    press_mods(&mut h, Key::F1, Modifiers::NONE);
    assert_eq!(h.state().mode(), Mode::Help);
    press_mods(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(h.state().mode(), Mode::Home);
}

// ---------------------------------------------------------------- the real engine

#[test]
fn the_symplex_engine_simplifies_for_real() {
    let mut h = harness(AkinoApp::new().expect("app"));
    author(&mut h, "x+x");
    letter(&mut h, 's');
    press(&mut h, Key::Enter); // the form's defaults (ADR 0027 §5)
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].expr(), Some(&mul(vec![int(2), sym("x")])));
}
