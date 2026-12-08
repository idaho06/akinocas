//! The help pages that list keys (implementation-plan P9.1a; ADR 0031 §5): built from the
//! registry and the effective key map, so a `keymap.toml` rebind shows. A row lists every key
//! the command has in that mode, joined by `, ` in binding order (`F9, +`), with the command's
//! name and description; a command with no key in the mode, or not available, is left out (P).
//! The `?` page has one section per mode that has keys, in the order Home, Select, Author,
//! Plot, Form, Menu, Palette, Help (P).

use acas_commands::{HelpKind, HelpPage, HelpRow, Mode, Registry, syntax_page};
use acas_keys::KeyMap;
use acas_keys::help::page;

fn registry() -> Registry {
    Registry::builtin()
}

fn defaults() -> KeyMap {
    KeyMap::defaults(&registry())
}

fn rows(page: &HelpPage) -> Vec<&HelpRow> {
    page.sections.iter().flat_map(|s| &s.rows).collect()
}

fn row<'a>(page: &'a HelpPage, label: &str) -> &'a HelpRow {
    rows(page)
        .into_iter()
        .find(|r| r.label == label)
        .unwrap_or_else(|| panic!("no row {label} in {page:?}"))
}

#[test]
fn f1_in_home_lists_the_home_keys() {
    let page = page(HelpKind::Context(Mode::Home), &registry(), &defaults());
    assert_eq!(page.title, "Keys in HOME mode");
    assert_eq!(page.sections.len(), 1);
    let simplify = row(&page, "Simplify");
    assert_eq!(simplify.keys, "S");
    assert_eq!(
        simplify.detail,
        registry()
            .get("algebra.simplify")
            .expect("spec")
            .description
    );
    assert_eq!(row(&page, "Context help").keys, "F1");
    // Only Home's commands: the author line's Enter is not here.
    assert!(rows(&page).iter().all(|r| r.label != "Accept"));
}

#[test]
fn f1_in_plot_lists_every_key_of_a_command_in_binding_order() {
    let page = page(HelpKind::Context(Mode::Plot), &registry(), &defaults());
    assert_eq!(page.title, "Keys in PLOT mode");
    assert_eq!(row(&page, "Zoom in").keys, "F9, +");
}

#[test]
fn a_command_without_a_key_in_the_mode_is_left_out() {
    let page = page(HelpKind::Context(Mode::Home), &registry(), &defaults());
    // Export LaTeX is a menu-only command.
    assert!(rows(&page).iter().all(|r| r.label != "Export LaTeX"));
}

#[test]
fn a_rebind_shows_on_the_page() {
    let (map, issues) = KeyMap::merge(&registry(), r#""algebra.simplify" = "Y""#);
    assert!(issues.is_empty(), "{issues:?}");
    let page = page(HelpKind::Context(Mode::Home), &registry(), &map);
    assert_eq!(row(&page, "Simplify").keys, "Y");
}

#[test]
fn an_unbound_command_is_left_out() {
    let (map, issues) = KeyMap::merge(&registry(), r#""algebra.simplify" = """#);
    assert!(issues.is_empty(), "{issues:?}");
    let page = page(HelpKind::Context(Mode::Home), &registry(), &map);
    assert!(rows(&page).iter().all(|r| r.label != "Simplify"));
}

#[test]
fn the_keys_page_has_a_section_per_mode_in_order() {
    let page = page(HelpKind::Keys, &registry(), &defaults());
    assert_eq!(page.title, "Keys");
    let headings: Vec<&str> = page.sections.iter().map(|s| s.heading.as_str()).collect();
    assert_eq!(
        headings,
        [
            "HOME", "SELECT", "AUTHOR", "PLOT", "FORM", "MENU", "PALETTE", "HELP"
        ]
    );
    for section in &page.sections {
        assert!(!section.rows.is_empty(), "{}", section.heading);
    }
    let help = page.sections.last().expect("help");
    let close = help
        .rows
        .iter()
        .find(|r| r.label == "Close help")
        .expect("close");
    assert_eq!(close.keys, "Esc, F1");
}

#[test]
fn the_syntax_kind_is_the_syntax_page() {
    assert_eq!(
        page(HelpKind::Syntax, &registry(), &defaults()),
        syntax_page()
    );
}
