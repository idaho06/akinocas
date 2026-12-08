//! The help pane's commands and the syntax page (implementation-plan P9.1a; ADR 0021 §9,
//! ADR 0031 §4–§5; derive-reference check 49). `F1` opens the keys of the current mode, `?`
//! every key and Help ▸ Input syntax the syntax reference, in Help mode; `Esc` or `F1` closes the
//! pane, back to the mode it was opened from; the arrows and `PgUp`/`PgDn` scroll it through an
//! effect, because the app's scroll area owns the offset (P).

use std::collections::BTreeSet;

use acas_commands::{
    Action, AppState, CommandId, Effect, HelpKind, HelpScroll, Mode, Registry, syntax_page, update,
};

fn registry() -> Registry {
    Registry::builtin()
}

fn run(state: &mut AppState, id: &str) -> Vec<Effect> {
    update(state, &registry(), Action::Run(CommandId::new(id)))
}

fn in_mode(mode: Mode) -> AppState {
    let mut state = AppState::new();
    state.mode = mode;
    state
}

// ---------------------------------------------------------------- open and close

#[test]
fn f1_opens_the_keys_of_the_current_mode() {
    for mode in [Mode::Home, Mode::Select, Mode::Plot] {
        let mut state = in_mode(mode);
        assert!(run(&mut state, "help.context").is_empty(), "{mode:?}");
        assert_eq!(state.mode, Mode::Help, "{mode:?}");
        assert_eq!(state.help, Some(HelpKind::Context(mode)), "{mode:?}");
    }
}

#[test]
fn esc_closes_help_back_to_the_mode_it_was_opened_from() {
    for mode in [Mode::Home, Mode::Plot] {
        let mut state = in_mode(mode);
        run(&mut state, "help.context");
        assert!(run(&mut state, "help.close").is_empty());
        assert_eq!(state.mode, mode);
        assert_eq!(state.help, None);
    }
}

#[test]
fn f1_from_the_author_line_keeps_its_text() {
    let mut state = in_mode(Mode::Author);
    state.author = "x^2 +".to_string();
    run(&mut state, "help.context");
    assert_eq!(state.help, Some(HelpKind::Context(Mode::Author)));
    run(&mut state, "help.close");
    assert_eq!(state.mode, Mode::Author);
    assert_eq!(state.author, "x^2 +");
}

#[test]
fn question_mark_opens_every_key_and_the_menu_item_the_syntax() {
    let mut state = in_mode(Mode::Home);
    run(&mut state, "help.keys");
    assert_eq!(state.help, Some(HelpKind::Keys));
    run(&mut state, "help.close");
    run(&mut state, "help.syntax");
    assert_eq!(state.help, Some(HelpKind::Syntax));
    assert_eq!(state.mode, Mode::Help);
}

#[test]
fn the_help_keys_scroll_the_pane_through_an_effect() {
    let mut state = in_mode(Mode::Home);
    run(&mut state, "help.keys");
    for (id, step) in [
        ("help.line_up", HelpScroll::LineUp),
        ("help.line_down", HelpScroll::LineDown),
        ("help.page_up", HelpScroll::PageUp),
        ("help.page_down", HelpScroll::PageDown),
    ] {
        assert_eq!(run(&mut state, id), vec![Effect::ScrollHelp(step)], "{id}");
        assert_eq!(state.mode, Mode::Help, "{id}");
        assert_eq!(state.help, Some(HelpKind::Keys), "{id}");
    }
}

#[test]
fn the_help_commands_are_available() {
    let registry = registry();
    for id in [
        "help.context",
        "help.keys",
        "help.syntax",
        "help.close",
        "help.line_up",
        "help.line_down",
        "help.page_up",
        "help.page_down",
    ] {
        assert!(registry.is_available(id), "{id}");
    }
    assert!(registry.is_enabled("help.syntax", Mode::Plot));
}

#[test]
fn a_math_command_is_refused_in_help_mode() {
    let mut state = in_mode(Mode::Home);
    run(&mut state, "help.keys");
    run(&mut state, "algebra.simplify");
    assert_eq!(state.mode, Mode::Help);
    assert_eq!(state.status_text(&registry()), "Simplify: not in HELP mode");
}

// ---------------------------------------------------------------- the syntax page

/// The rule ids of `input-syntax.md`: every `**<id> (` that starts a rule, such as `**M1 (D)**`.
fn syntax_rule_ids() -> BTreeSet<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.docs/input-syntax.md");
    let text = std::fs::read_to_string(path).expect("input-syntax.md");
    text.split("**")
        .filter_map(|part| part.split_once(" (").map(|(id, _)| id))
        .filter(|id| is_rule_id(id))
        .map(str::to_string)
        .collect()
}

/// An upper-case letter or two, digits, then an optional lower-case letter: `M1`, `L2a`, `ML13`.
fn is_rule_id(text: &str) -> bool {
    let letters = text.chars().take_while(char::is_ascii_uppercase).count();
    let rest = &text[letters..];
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let tail = &rest[digits..];
    (1..=2).contains(&letters)
        && digits > 0
        && (tail.is_empty() || (tail.len() == 1 && tail.chars().all(|c| c.is_ascii_lowercase())))
}

#[test]
fn the_syntax_page_has_sections_with_examples() {
    let page = syntax_page();
    assert!(!page.title.is_empty());
    assert!(page.sections.len() >= 5, "{:?}", page.sections.len());
    for section in &page.sections {
        assert!(!section.heading.is_empty());
        assert!(!section.rows.is_empty(), "{}", section.heading);
        for row in &section.rows {
            assert!(!row.keys.is_empty(), "{row:?}");
            assert!(!row.label.is_empty(), "{row:?}");
        }
    }
}

#[test]
fn every_rule_id_on_the_syntax_page_is_in_input_syntax() {
    let known = syntax_rule_ids();
    assert!(known.contains("M1") && known.contains("L2a"), "{known:?}");
    let page = syntax_page();
    let mut named = 0;
    for row in page.sections.iter().flat_map(|s| &s.rows) {
        if row.detail.is_empty() {
            continue;
        }
        assert!(is_rule_id(&row.detail), "not a rule id: {row:?}");
        assert!(
            known.contains(&row.detail),
            "unknown rule {}: {row:?}",
            row.detail
        );
        named += 1;
    }
    assert!(named >= 10, "only {named} rows name a rule");
}

#[test]
fn the_syntax_page_covers_the_main_topics() {
    let page = syntax_page();
    let text: String = page
        .sections
        .iter()
        .flat_map(|s| s.rows.iter().map(|r| format!("{} {} ", r.keys, r.label)))
        .collect();
    for needle in [":=", "#", "sqrt", "pi", "`", "=", "[", "^"] {
        assert!(text.contains(needle), "{needle} missing");
    }
}
