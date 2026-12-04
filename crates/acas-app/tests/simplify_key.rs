//! `S` hard-wired to Simplify (P2.9; temporary until the command registry in Phase 5), and the
//! status line showing the highlighted entry's origin (interaction.md §1). Headless with
//! `egui_kittest` and a scripted `FakeEngine`, plus one smoke test with the symplex engine.

mod common;
use common::*;

use acas_app::app::{AkinoApp, DEFAULT_TIME_LIMIT_MS, eval_settings};
use acas_engine::{
    AngleUnit as EngineAngle, Assumption, Domain as EngineDomain, EngineError, EngineOp,
    EngineOutput, Env, EvalSettings, FakeEngine, SimplifyOptions, VarDomain,
};
use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use std::collections::BTreeMap;

use acas_session::{AngleUnit, Domain, Provenance, SessionSettings};
use eframe::egui::Key;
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

fn requests(h: &App<FakeEngine>) -> Vec<Expr> {
    h.state()
        .engine()
        .expect("an engine")
        .requests()
        .iter()
        .map(|r| match &r.op {
            EngineOp::Simplify { expr, .. } => expr.clone(),
            other => panic!("only Simplify is sent, got {other:?}"),
        })
        .collect()
}

#[test]
fn s_simplifies_the_highlighted_entry_into_a_new_one() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    author(&mut h, "x+x");
    letter(&mut h, 's');
    assert_eq!(requests(&h), [typed("x+x")]);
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
            args: BTreeMap::new(),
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
fn s_sends_default_options_no_definitions_and_the_session_settings() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    author(&mut h, "x+x");
    letter(&mut h, 's');
    let reqs = h.state().engine().expect("an engine").requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].time_limit_ms, DEFAULT_TIME_LIMIT_MS);
    assert_eq!(DEFAULT_TIME_LIMIT_MS, 30_000, "ADR 0024 §6");
    assert_eq!(
        reqs[0].op,
        EngineOp::Simplify {
            expr: typed("x+x"),
            options: SimplifyOptions::default(),
        }
    );
    assert_eq!(reqs[0].env, Env::default());
    assert_eq!(
        reqs[0].settings,
        eval_settings(&SessionSettings::default()).expect("default settings convert")
    );
}

// ---------------------------------------------------------------- settings conversion (P4.1b)

#[test]
fn default_session_settings_convert_to_default_eval_settings() {
    assert_eq!(
        eval_settings(&SessionSettings::default()),
        Ok(EvalSettings::default())
    );
}

#[test]
fn domain_angle_unit_and_assumptions_convert() {
    let session = SessionSettings {
        domain: Domain::Complex,
        angle_unit: AngleUnit::Degree,
        assumptions: vec!["x > 0".into(), "n integer".into()],
        ..SessionSettings::default()
    };
    assert_eq!(
        eval_settings(&session),
        Ok(EvalSettings {
            domain: EngineDomain::Complex,
            angle_unit: EngineAngle::Degree,
            assumptions: vec![
                Assumption {
                    var: acas_expr::Name::new("x"),
                    domain: VarDomain::Positive,
                },
                Assumption {
                    var: acas_expr::Name::new("n"),
                    domain: VarDomain::Integer,
                },
            ],
        })
    );
}

#[test]
fn an_unreadable_assumption_is_an_error() {
    let session = SessionSettings {
        assumptions: vec!["x > 0".into(), "x positive".into()],
        ..SessionSettings::default()
    };
    assert!(matches!(
        eval_settings(&session),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn s_works_on_the_highlighted_entry_not_the_last() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    author(&mut h, "x+x");
    author(&mut h, "y");
    press(&mut h, Key::ArrowUp);
    letter(&mut h, 's');
    assert_eq!(requests(&h), [typed("x+x")]);
    assert_eq!(h.state().session().entries().len(), 3);
    assert_eq!(h.state().highlighted(), Some(3));
    assert_eq!(h.state().status_text(), "Simplify(#1)");
}

#[test]
fn the_status_line_shows_the_highlighted_entrys_origin() {
    let mut h = app(vec![Ok(vec![typed("2x")])]);
    h.run();
    assert_eq!(h.state().status_text(), "", "nothing highlighted");
    author(&mut h, "x+x");
    assert_eq!(h.state().status_text(), "typed");
    letter(&mut h, 's');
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
    assert_eq!(h.state().session().entries().len(), 1);
    assert_eq!(h.state().highlighted(), Some(1));
    let status = h.state().status_text();
    assert!(status.contains("unsupported: no rule"), "{status}");
    assert!(h.query_by_label_contains("unsupported: no rule").is_some());
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.state().status_text(), "typed", "the next key clears it");
}

#[test]
fn an_empty_answer_is_an_error() {
    let mut h = app(vec![Ok(vec![])]);
    author(&mut h, "x+x");
    letter(&mut h, 's');
    assert_eq!(h.state().session().entries().len(), 1);
    assert_ne!(h.state().status_text(), "typed");
}

#[test]
fn s_with_no_entries_asks_the_engine_nothing() {
    let mut h = app(vec![]);
    letter(&mut h, 's');
    assert!(requests(&h).is_empty());
    assert!(h.state().session().entries().is_empty());
}

#[test]
fn s_in_the_author_line_is_text() {
    let mut h = app(vec![]);
    author(&mut h, "x");
    letter(&mut h, 'a');
    letter(&mut h, 's');
    assert!(requests(&h).is_empty());
    assert_eq!(h.state().author_text(), "s");
}

#[test]
fn the_symplex_engine_simplifies_for_real() {
    let mut h = harness(AkinoApp::new().expect("app"));
    author(&mut h, "x+x");
    letter(&mut h, 's');
    let entries = h.state().session().entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1].expr(), Some(&mul(vec![int(2), sym("x")])));
}
