//! The help pages that list keys: built from the registry and the effective key map, so a
//! rebind shows.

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
/// [`acas_commands::library_page`].
pub fn page(kind: HelpKind, registry: &Registry, keymap: &KeyMap) -> HelpPage {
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
                title: format!("Keys in {} mode", mode.name()),
                sections,
            }
        }
        HelpKind::Keys => HelpPage {
            title: "Keys".to_string(),
            sections: Mode::ALL
                .into_iter()
                .map(|mode| mode_section(mode, registry, keymap))
                .filter(|section| !section.rows.is_empty())
                .collect(),
        },
    }
}

/// One mode's key section: the mode's upper-case name as the heading, its rows.
fn mode_section(mode: Mode, registry: &Registry, keymap: &KeyMap) -> HelpSection {
    HelpSection {
        description: String::new(),
        heading: mode.name().to_string(),
        rows: mode_rows(mode, registry, keymap),
    }
}

/// The rows of one mode's key section: every available command that has at least one binding
/// in `mode`, in registry order, one row each with every key sequence bound to the command in
/// `mode` (in binding order, joined by `, `), its name and its description.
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
            label: spec.name.clone(),
            detail: spec.description.clone(),
        });
    }
    rows
}
