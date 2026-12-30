//! The help pages that list keys: built from the registry and the effective key map, so a
//! rebind shows. The key pages read their text in the registry's language; the syntax,
//! functions and library pages, and the definitions part of the AUTHOR mode key page, stay
//! English.

use acas_commands::{
    HelpKind, HelpPage, HelpRow, HelpSection, Mode, Registry, author_sections, functions_page,
    library_page, syntax_page,
};

use crate::keymap::KeyMap;

/// The page of `kind`: for [`HelpKind::Context`] the keys of that mode — in AUTHOR mode
/// followed by [`author_sections`], the reserved names and how to define and declare — for
/// [`HelpKind::Keys`] every mode's keys, for [`HelpKind::Syntax`]
/// [`acas_commands::syntax_page`], for [`HelpKind::Functions`]
/// [`acas_commands::functions_page`] and for [`HelpKind::Library`]
/// [`acas_commands::library_page`]. The key pages' titles, mode headings and mode names come
/// from the catalog of the registry's language ([`Registry::lang`]), with the English text as
/// the fallback, and a command row shows the command's [`acas_commands::CommandSpec::title`]
/// and [`acas_commands::CommandSpec::summary`].
pub fn page(kind: HelpKind, registry: &Registry, keymap: &KeyMap) -> HelpPage {
    let lang = registry.lang();
    match kind {
        HelpKind::Syntax => syntax_page(),
        HelpKind::Functions => functions_page(),
        HelpKind::Library => library_page(),
        HelpKind::Context(mode) => {
            let mut sections = vec![mode_section(mode, registry, keymap)];
            if mode == Mode::Author {
                sections.extend(author_sections());
            }
            HelpPage {
                title: acas_i18n::format_or(
                    lang,
                    "app-help-keys-in-mode",
                    &[("mode", &mode.name_in(lang))],
                    &format!("Keys in {} mode", mode.name_in(lang)),
                ),
                sections,
            }
        }
        HelpKind::Keys => HelpPage {
            title: acas_i18n::text_or(lang, "help-keys-title", "Keys"),
            sections: Mode::ALL
                .into_iter()
                .map(|mode| mode_section(mode, registry, keymap))
                .filter(|section| !section.rows.is_empty())
                .collect(),
        },
    }
}

/// One mode's key section: the mode's name in the registry's language as the heading, its rows.
fn mode_section(mode: Mode, registry: &Registry, keymap: &KeyMap) -> HelpSection {
    HelpSection {
        description: String::new(),
        heading: mode.name_in(registry.lang()),
        rows: mode_rows(mode, registry, keymap),
    }
}

/// The rows of one mode's key section: every available command that has at least one binding
/// in `mode`, in registry order, one row each with every key sequence bound to the command in
/// `mode` (in binding order, joined by `, `), its title and its summary.
fn mode_rows(mode: Mode, registry: &Registry, keymap: &KeyMap) -> Vec<HelpRow> {
    let mut rows = Vec::new();
    for spec in registry.iter() {
        if !spec.available {
            continue;
        }
        let keys: Vec<String> = keymap
            .of_mode(mode)
            .iter()
            .filter(|(_, id)| id == &spec.id)
            .map(|(seq, _)| seq.to_string())
            .collect();
        if keys.is_empty() {
            continue;
        }
        rows.push(HelpRow {
            keys: keys.join(", "),
            label: spec.title().to_string(),
            detail: spec.summary().to_string(),
        });
    }
    rows
}
