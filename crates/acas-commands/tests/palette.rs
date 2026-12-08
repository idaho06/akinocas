//! The command palette's matcher (implementation-plan P6.5 loop a; ADR 0027 §16; interaction.md
//! §2): our own matcher over the commands' display names, case-insensitive, ranking a prefix
//! first, then a word start, then a subsequence; within a rank, registry order. The candidates
//! (P) are the commands with a menu item plus the other Home/Select commands, except the moves
//! and the plumbing (`nav.*`, `select.*`, `menu.*`, `palette.*`, `job.*`); greyed commands are
//! listed too (the palette shows them greyed and refuses them).

use acas_commands::{Mode, Registry};

fn registry() -> Registry {
    Registry::builtin()
}

/// The ids the palette lists for `query`, in order.
fn ids(query: &str) -> Vec<String> {
    registry()
        .palette_matches(query, Mode::Home)
        .iter()
        .map(|spec| spec.id.as_str().to_string())
        .collect()
}

fn position(list: &[String], id: &str) -> usize {
    list.iter()
        .position(|i| i == id)
        .unwrap_or_else(|| panic!("{id} not in {list:?}"))
}

#[test]
fn an_empty_query_lists_every_candidate_in_registry_order() {
    let all = ids("");
    for id in [
        "algebra.simplify",
        "calculus.diff",
        "author.start",
        "author.insert_entry", // Edit ▸ Insert entry, though its keys are Author/Form keys
        "entry.reevaluate",
        "app.quit",
        "session.declare", // greyed: listed, refused when run
    ] {
        assert!(all.contains(&id.to_string()), "{id} in {all:?}");
    }
    for id in [
        "nav.next",
        "select.parent",
        "menu.open",
        "menu.close",
        "palette.open",
        "job.cancel",
        "form.submit",
        "author.accept",
    ] {
        assert!(!all.contains(&id.to_string()), "{id} not in {all:?}");
    }
    let registry = registry();
    let order: Vec<String> = registry
        .iter()
        .map(|s| s.id.as_str().to_string())
        .filter(|id| all.contains(id))
        .collect();
    assert_eq!(all, order);
}

#[test]
fn a_prefix_ranks_before_a_word_start_before_a_subsequence() {
    // `in`: Integrate (prefix), Zoom in (a word starts with it), Differentiate (`i…n` inside).
    let list = ids("in");
    let prefix = position(&list, "calculus.integrate");
    let word = position(&list, "view.zoom_in");
    let subsequence = position(&list, "calculus.diff");
    assert!(prefix < word && word < subsequence, "{list:?}");
}

#[test]
fn every_prefix_match_comes_first() {
    let list = ids("in");
    let prefixed = [
        "author.insert_entry",
        "author.insert_entry_paren", // a Home command since ADR 0030 §1
        "calculus.integrate",
        "matrix.inverse",
        "session.input_mode",
        "help.syntax",
    ];
    for id in prefixed {
        assert!(position(&list, id) < prefixed.len(), "{id}: {list:?}");
    }
}

#[test]
fn within_a_rank_the_registry_order_holds() {
    let list = ids("s");
    assert!(position(&list, "algebra.simplify") < position(&list, "algebra.solve"));
    assert!(position(&list, "algebra.solve") < position(&list, "algebra.substitute"));
}

#[test]
fn matching_ignores_case() {
    assert_eq!(
        ids("INT").first().map(String::as_str),
        Some("calculus.integrate")
    );
    assert_eq!(ids("int"), ids("INT"));
}

#[test]
fn a_subsequence_matches_in_order_only() {
    assert!(ids("dfr").contains(&"calculus.diff".to_string()));
    assert!(!ids("rfd").contains(&"calculus.diff".to_string()));
}

#[test]
fn nothing_matches_nothing() {
    assert!(ids("qqq").is_empty());
}

#[test]
fn greyed_commands_match_too() {
    assert!(ids("theme").contains(&"view.theme".to_string()));
}
