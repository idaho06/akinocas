//! The help pages that list keys (implementation-plan P9.1a; ADR 0031 §5): built from the
//! registry and the effective key map, so a `keymap.toml` rebind shows.

use acas_commands::{HelpKind, HelpPage, HelpRow, HelpSection, Mode, Registry, syntax_page};

use crate::keymap::KeyMap;

/// The page of `kind`: for [`HelpKind::Context`] the keys of that mode, for
/// [`HelpKind::Keys`] every mode's keys, for [`HelpKind::Syntax`]
/// [`acas_commands::syntax_page`].
pub fn page(kind: HelpKind, registry: &Registry, keymap: &KeyMap) -> HelpPage {
    match kind {
        HelpKind::Syntax => syntax_page(),
        HelpKind::Context(mode) => HelpPage {
            title: format!("Keys in {} mode", mode_name(mode)),
            sections: vec![HelpSection {
                heading: mode_name(mode).to_string(),
                rows: mode_rows(mode, registry, keymap),
            }],
        },
        HelpKind::Keys => HelpPage {
            title: "Keys".to_string(),
            sections: [
                Mode::Home,
                Mode::Select,
                Mode::Author,
                Mode::Plot,
                Mode::Form,
                Mode::Menu,
                Mode::Palette,
                Mode::Help,
            ]
            .into_iter()
            .filter_map(|mode| {
                let rows = mode_rows(mode, registry, keymap);
                if rows.is_empty() {
                    None
                } else {
                    Some(HelpSection {
                        heading: mode_name(mode).to_string(),
                        rows,
                    })
                }
            })
            .collect(),
        },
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

/// The mode's upper-case name, as the status line shows it: `HOME`, `SELECT`, `AUTHOR`,
/// `PLOT`, `FORM`, `MENU`, `PALETTE`, `HELP`.
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Home => "HOME",
        Mode::Select => "SELECT",
        Mode::Author => "AUTHOR",
        Mode::Plot => "PLOT",
        Mode::Form => "FORM",
        Mode::Menu => "MENU",
        Mode::Palette => "PALETTE",
        Mode::Help => "HELP",
    }
}
