//! `S` hard-wired to Simplify (P2.9; temporary until the command registry in Phase 5), and the
//! status line showing the highlighted entry's origin (interaction.md §1). Headless with
//! `egui_kittest` and a scripted `FakeEngine`, plus one smoke test with the symplex engine.

use acas_app::app::AkinoApp;
use acas_app::fonts::install_fonts;
use acas_engine::{EngineError, EngineOp, FakeEngine};
use acas_expr::Expr;
use acas_expr::build::*;
use acas_expr::parser::{ParseContext, parse};
use acas_session::Provenance;
use eframe::egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type App<E> = Harness<'static, AkinoApp<E>>;

fn harness<E: acas_engine::Engine + 'static>(app: AkinoApp<E>) -> App<E> {
    Harness::builder()
        .with_size([900.0, 600.0])
        .with_max_steps(40)
        .with_context_setup(install_fonts)
        .build_ui_state(|ui, app: &mut AkinoApp<E>| app.show(ui), app)
}

/// An app whose engine gives these responses, in order.
fn app(responses: Vec<Result<Vec<Expr>, EngineError>>) -> App<FakeEngine> {
    harness(AkinoApp::with_engine(FakeEngine::with_responses(responses)).expect("app"))
}

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn press_with<E: acas_engine::Engine>(h: &mut App<E>, key: Key, text: Option<&str>) {
    h.event(key_event(key, true));
    if let Some(t) = text {
        h.event(Event::Text(t.into()));
    }
    h.event(key_event(key, false));
    h.run_steps(3);
}

fn press<E: acas_engine::Engine>(h: &mut App<E>, key: Key) {
    press_with(h, key, None);
}

fn letter<E: acas_engine::Engine>(h: &mut App<E>, c: char) {
    let key = Key::from_name(&c.to_ascii_uppercase().to_string()).expect("letter key");
    press_with(h, key, Some(&c.to_string()));
}

/// `A`, the text, `Enter`.
fn author<E: acas_engine::Engine>(h: &mut App<E>, input: &str) {
    letter(h, 'a');
    for c in input.chars() {
        h.event(Event::Text(c.to_string()));
    }
    h.run_steps(3);
    press(h, Key::Enter);
}

fn typed(text: &str) -> Expr {
    parse(text, &ParseContext::default()).unwrap_or_else(|e| panic!("{text}: {e:?}"))
}

fn requests(h: &App<FakeEngine>) -> Vec<Expr> {
    h.state()
        .engine()
        .requests()
        .iter()
        .map(|r| match &r.op {
            EngineOp::Simplify(expr) => expr.clone(),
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
    assert_eq!(entries[1].expr, typed("2x"));
    assert_eq!(entries[1].input, None, "a result has no typed input");
    assert_eq!(
        entries[1].provenance,
        Provenance::Command {
            command: "algebra.simplify".into(),
            inputs: vec![entries[0].id],
            selection: None,
        }
    );
    assert_eq!(
        h.state().highlighted(),
        Some(2),
        "the result is highlighted"
    );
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
    assert_eq!(entries[1].expr, mul(vec![int(2), sym("x")]));
}
