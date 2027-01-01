//! The output base on the typeset forms: Copy as LaTeX, Copy as MathML and Export LaTeX write
//! numbers in the session's `radix_out`; Copy as text, Copy session as text and the session's
//! own canonical text stay in base 10.

use acas_commands::export::latex_document;
use acas_commands::{Action, AppState, CommandId, Effect, Registry, display_style, update};
use acas_expr::parser::parse;
use acas_expr::{NumberStyle, print_canonical};
use acas_session::{Provenance, Session, SessionSettings};

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &Registry::builtin(), Action::Run(CommandId::new(id)))
}

fn with_radix(texts: &[&str], radix_out: u32) -> AppState {
    let mut state = AppState::new();
    state.session.set_settings(SessionSettings {
        radix_out,
        ..SessionSettings::default()
    });
    for text in texts {
        let expr = parse(text, &state.session.parse_context()).expect("parses");
        let id = state
            .session
            .append(expr, Some(text.to_string()), Provenance::Authored);
        state.highlight = Some(id);
    }
    state
}

fn copied(effects: Vec<Effect>) -> String {
    match <[Effect; 1]>::try_from(effects) {
        Ok([Effect::CopyText(text)]) => text,
        other => panic!("expected one copy: {other:?}"),
    }
}

// ---- the style of a session ----

#[test]
fn the_display_style_follows_the_settings() {
    assert_eq!(
        display_style(&SessionSettings::default(), 6),
        NumberStyle::new(10, 6)
    );
    let settings = SessionSettings {
        radix_out: 16,
        digits: Some(9),
        ..SessionSettings::default()
    };
    assert_eq!(display_style(&settings, 6), NumberStyle::new(16, 9));
    let settings = SessionSettings {
        radix_out: 2,
        ..SessionSettings::default()
    };
    assert_eq!(display_style(&settings, 10), NumberStyle::new(2, 10));
}

// ---- copy ----

#[test]
fn copy_as_latex_follows_the_output_base() {
    let mut state = with_radix(&["32"], 2);
    assert_eq!(copied(run(&mut state, "entry.copy_latex")), "100000");
}

#[test]
fn copy_as_mathml_follows_the_output_base() {
    let mut state = with_radix(&["x^4"], 2);
    let mathml = copied(run(&mut state, "entry.copy_mathml"));
    assert!(mathml.contains("<mn>100</mn>"), "{mathml}");
    assert!(!mathml.contains("<mn>4</mn>"), "{mathml}");
}

#[test]
fn copy_as_libreoffice_formula_follows_the_output_base() {
    let mut state = with_radix(&["x^4"], 2);
    assert_eq!(copied(run(&mut state, "entry.copy_starmath")), "x^{100}");
}

#[test]
fn copy_as_text_stays_in_base_ten() {
    let mut state = with_radix(&["32"], 2);
    assert_eq!(copied(run(&mut state, "entry.copy_text")), "32");
}

#[test]
fn copy_session_as_text_stays_in_base_ten() {
    let mut state = with_radix(&["32", "x^4 - 1"], 16);
    let text = copied(run(&mut state, "session.copy_text"));
    assert!(text.contains("32") && text.contains("x^4 - 1"), "{text}");
}

#[test]
fn a_session_in_base_ten_copies_as_before() {
    let mut state = with_radix(&["32"], 10);
    assert_eq!(copied(run(&mut state, "entry.copy_latex")), "32");
}

// ---- export ----

#[test]
fn export_latex_follows_the_output_base() {
    let mut s = Session::new();
    s.set_settings(SessionSettings {
        radix_out: 2,
        ..SessionSettings::default()
    });
    let expr = parse("x^4 + 32", &s.parse_context()).expect("parses");
    s.append(expr, Some("x^4 + 32".into()), Provenance::Authored);
    let doc = latex_document(&s);
    assert!(doc.contains("x^{100} + 100000"), "{doc}");
}

#[test]
fn the_canonical_text_of_an_entry_never_changes() {
    let state = with_radix(&["x^4 + 32"], 2);
    let expr = state
        .session
        .by_position(1)
        .unwrap()
        .expr()
        .unwrap()
        .clone();
    assert_eq!(print_canonical(&expr), "x^4 + 32");
}
