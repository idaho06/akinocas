//! The key help pages in Spanish: titles, headings and rows, and the catalog's completeness for
//! the modes.

use acas_commands::{HelpKind, Lang, Mode, Registry};
use acas_keys::KeyMap;
use acas_keys::help::page;

fn spanish() -> Registry {
    Registry::builtin().localized(Lang::Es)
}

#[test]
fn every_mode_has_a_spanish_name() {
    for mode in Mode::ALL {
        let id = format!("mode-{}", mode.name().to_lowercase());
        assert!(acas_i18n::has(Lang::Es, &id), "{id}");
    }
}

#[test]
fn a_context_page_is_titled_headed_and_filled_in_spanish() {
    let registry = spanish();
    let keymap = KeyMap::defaults(&registry);
    let page = page(HelpKind::Context(Mode::Home), &registry, &keymap);
    assert_eq!(page.title, "Teclas del modo INICIO");
    assert_eq!(page.sections[0].heading, "INICIO");
    let simplify = page.sections[0]
        .rows
        .iter()
        .find(|row| row.label == "Simplificar")
        .expect("the Simplify row");
    assert_eq!(simplify.keys, "S");
    assert_eq!(simplify.detail, "Simplificar la parte seleccionada.");
}

#[test]
fn the_keys_page_lists_every_mode_in_spanish() {
    let registry = spanish();
    let keymap = KeyMap::defaults(&registry);
    let page = page(HelpKind::Keys, &registry, &keymap);
    assert_eq!(page.title, "Teclas");
    let headings: Vec<&str> = page.sections.iter().map(|s| s.heading.as_str()).collect();
    assert!(headings.contains(&"SELECCIÓN"), "{headings:?}");
    assert!(headings.contains(&"GRÁFICA"), "{headings:?}");
}

#[test]
fn the_english_pages_keep_their_titles() {
    let registry = Registry::builtin();
    let keymap = KeyMap::defaults(&registry);
    let context = page(HelpKind::Context(Mode::Home), &registry, &keymap);
    assert_eq!(context.title, "Keys in HOME mode");
    assert_eq!(context.sections[0].heading, "HOME");
    assert_eq!(page(HelpKind::Keys, &registry, &keymap).title, "Keys");
}
