//! The translated registry and menus: command titles and summaries beside the English names,
//! menu labels and mnemonics, the palette's matching, and the completeness of the Spanish
//! catalog for all of them.

use std::collections::BTreeSet;

use acas_commands::{
    Action, AppState, CommandId, Lang, Menu, MenuValue, Mode, Registry, Setting, update,
};

fn english() -> Registry {
    Registry::builtin()
}

fn spanish() -> Registry {
    Registry::builtin().localized(Lang::Es)
}

fn title<'a>(registry: &'a Registry, id: &str) -> &'a str {
    registry.get(id).expect("a command").title()
}

fn command_id(id: &str) -> String {
    format!("cmd-{}", id.replace('.', "-"))
}

/// The id form of an English label: `Numbers and finance` → `numbers-and-finance`.
fn slug(label: &str) -> String {
    label.to_lowercase().replace(' ', "-")
}

/// The message id of each title, item and submenu value of the English menus.
fn menu_ids() -> Vec<String> {
    let mut ids = Vec::new();
    for menu in english().menus() {
        ids.push(format!("menu-title-{}", slug(&menu.title)));
        for item in menu.items {
            let command = item.command.as_str();
            if command == "entry.copy" {
                // One label per copy format.
                for format in ["latex", "mathml", "text", "libreoffice"] {
                    ids.push(format!("menu-copy-entry-{format}"));
                }
            } else if command.is_empty() {
                ids.push(format!("menu-area-{}", slug(&item.label)));
            } else {
                ids.push(format!("menu-{}", command.replace('.', "-")));
            }
            for (label, value) in item.values {
                ids.push(match value {
                    MenuValue::Command(id) => format!("menu-{}", id.replace('.', "-")),
                    MenuValue::Library(id) => format!("menu-library-{id}"),
                    MenuValue::Demo(id) => format!("menu-demo-{id}"),
                    MenuValue::Setting(_) => format!("menu-value-{}", slug(&label)),
                });
            }
        }
    }
    ids
}

// ---------------------------------------------------------------- the registry

#[test]
fn a_translated_registry_keeps_the_english_names_beside_the_titles() {
    let registry = spanish();
    let diff = registry.get("calculus.diff").expect("a command");
    assert_eq!(diff.title(), "Derivar");
    assert_eq!(diff.summary(), "Derivar la parte seleccionada.");
    assert_eq!(diff.name, "Differentiate");
    assert_eq!(diff.description, "Differentiate the selected part.");
    assert_eq!(registry.display_name("calculus.diff"), "Derivar");
    assert_eq!(registry.lang(), Lang::Es);
}

#[test]
fn the_english_registry_shows_its_names() {
    let registry = english();
    assert_eq!(registry.lang(), Lang::En);
    for spec in registry.iter() {
        assert_eq!(spec.title(), spec.name);
        assert_eq!(spec.summary(), spec.description);
    }
    assert_eq!(spanish().localized(Lang::En), registry);
}

#[test]
fn every_command_has_a_spanish_name_and_description() {
    for spec in english().iter() {
        let id = command_id(spec.id.as_str());
        assert!(acas_i18n::has(Lang::Es, &id), "{id}");
        assert!(
            acas_i18n::attribute(Lang::Es, &id, "description").is_some(),
            "{id}"
        );
    }
}

#[test]
fn the_catalog_has_no_command_or_menu_message_left_over() {
    let mut used: BTreeSet<String> = english()
        .iter()
        .map(|spec| command_id(spec.id.as_str()))
        .collect();
    used.extend(menu_ids());
    for id in acas_i18n::ids(Lang::Es) {
        if id.starts_with("cmd-") || id.starts_with("menu-") {
            assert!(used.contains(&id), "{id}");
        }
    }
}

#[test]
fn messages_from_update_are_translated() {
    let mut state = AppState::new();
    state.system_lang = Lang::Es;
    update(
        &mut state,
        &spanish(),
        Action::Run(CommandId::new("algebra.simplify")),
    );
    update(
        &mut state,
        &spanish(),
        Action::Run(CommandId::new("form.submit")),
    );
    let text = state.status_text(&spanish());
    assert!(text.starts_with("Simplificar:"), "{text}");
}

#[test]
fn the_status_line_names_an_entrys_command_in_spanish() {
    let mut state = AppState::new();
    let expr = acas_expr::parser::parse("x", &state.session.parse_context()).expect("parses");
    let id = state.session.append(
        expr,
        None,
        acas_session::Provenance::Command {
            command: "calculus.diff".to_owned(),
            inputs: Vec::new(),
            selection: None,
            args: Default::default(),
            settings: state.session.settings().clone(),
        },
    );
    state.highlight = Some(id);
    let text = state.status_text(&spanish());
    assert!(text.starts_with("Derivar("), "{text}");
}

// ---------------------------------------------------------------- the menus

fn menus() -> Vec<Menu> {
    spanish().menus()
}

#[test]
fn every_menu_text_has_a_spanish_message() {
    for id in menu_ids() {
        assert!(acas_i18n::has(Lang::Es, &id), "{id}");
    }
}

#[test]
fn the_menus_are_translated_and_keep_their_commands_and_values() {
    let menus = menus();
    let titles: Vec<&str> = menus.iter().map(|menu| menu.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Archivo",
            "Editar",
            "Ver",
            "Álgebra",
            "Cálculo",
            "Matriz",
            "Declarar",
            "Gráfica",
            "Sesión",
            "Biblioteca",
            "Ayuda",
        ]
    );
    for (translated, original) in menus.iter().zip(english().menus()) {
        for (item, source) in translated.items.iter().zip(original.items) {
            assert_eq!(item.command, source.command);
            let values: Vec<MenuValue> = item.values.iter().map(|(_, v)| *v).collect();
            let expected: Vec<MenuValue> = source.values.iter().map(|(_, v)| *v).collect();
            assert_eq!(values, expected);
        }
    }
    let session = &menus[8];
    assert_eq!(session.items[0].label, "Modo de entrada");
    assert_eq!(session.items[0].values[0].0, "Carácter");
    assert!(matches!(
        session.items[0].values[0].1,
        MenuValue::Setting(Setting::InputMode(_))
    ));
}

#[test]
fn english_menu_letters_do_not_change() {
    let letters: String = english().menus().iter().map(|m| m.mnemonic).collect();
    assert_eq!(letters, "fevacmdpslh");
}

#[test]
fn spanish_menu_letters_are_typable_unique_and_in_their_labels() {
    let menus = menus();
    let mut titles = BTreeSet::new();
    for menu in &menus {
        assert!(menu.mnemonic.is_ascii_lowercase(), "{}", menu.title);
        assert!(menu.title.to_lowercase().contains(menu.mnemonic));
        assert!(titles.insert(menu.mnemonic), "{}", menu.title);
        let mut items = BTreeSet::new();
        for item in &menu.items {
            assert!(item.mnemonic.is_ascii_lowercase(), "{}", item.label);
            assert!(item.label.to_lowercase().contains(item.mnemonic));
            assert!(items.insert(item.mnemonic), "{}", item.label);
        }
    }
}

// ---------------------------------------------------------------- the palette

fn first_match(registry: &Registry, query: &str) -> String {
    registry
        .palette_matches(query, Mode::Home)
        .first()
        .unwrap_or_else(|| panic!("no match for {query}"))
        .id
        .as_str()
        .to_owned()
}

#[test]
fn the_palette_finds_the_title_and_the_english_name() {
    let registry = spanish();
    assert_eq!(first_match(&registry, "derivar"), "calculus.diff");
    assert_eq!(first_match(&registry, "differentiate"), "calculus.diff");
}

#[test]
fn the_palette_ignores_accents_both_ways() {
    let registry = spanish();
    assert_eq!(
        first_match(&registry, "resolucion"),
        "algebra.solve_general"
    );
    assert_eq!(first_match(&registry, "LÍMITE"), "calculus.limit");
    assert_eq!(first_match(&registry, "lim"), "calculus.limit");
    assert_eq!(title(&registry, "calculus.limit"), "Límite");
}
