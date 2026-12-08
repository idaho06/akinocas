//! The help pages that list keys (implementation-plan P9.1a; ADR 0031 §5): built from the
//! registry and the effective key map, so a `keymap.toml` rebind shows.

use acas_commands::{HelpKind, HelpPage, Registry};

use crate::keymap::KeyMap;

/// The page of `kind`: for [`HelpKind::Context`] the keys of that mode, for
/// [`HelpKind::Keys`] every mode's keys, for [`HelpKind::Syntax`]
/// [`acas_commands::syntax_page`].
pub fn page(kind: HelpKind, registry: &Registry, keymap: &KeyMap) -> HelpPage {
    let _ = (kind, registry, keymap);
    todo!("P9.1a: key pages")
}
