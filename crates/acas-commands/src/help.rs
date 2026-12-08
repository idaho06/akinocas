//! The help pane's model (implementation-plan P9.1a; ADR 0021 §9, ADR 0031 §4–§5;
//! derive-reference checks 49): which page the pane shows, how it scrolls, and the pages as
//! data the app draws. The key pages are built by `acas_keys::help::page` from the registry and
//! the effective key map, so a `keymap.toml` rebind shows; the syntax page is static text,
//! [`syntax_page`], whose rule ids are those of `input-syntax.md`.

use crate::spec::Mode;

/// The page the help pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpKind {
    /// `F1`: the keys of the mode help was opened from.
    Context(Mode),
    /// `?`: every key, grouped by mode.
    Keys,
    /// Help ▸ Input syntax: the syntax reference.
    Syntax,
}

/// A scroll step of the help pane ([`crate::Effect::ScrollHelp`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpScroll {
    /// `↑`: one line up.
    LineUp,
    /// `↓`: one line down.
    LineDown,
    /// `PgUp`: one pane height up.
    PageUp,
    /// `PgDn`: one pane height down.
    PageDown,
}

/// One page of help: a title and its sections, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpPage {
    /// The page's title.
    pub title: String,
    /// The sections, in order.
    pub sections: Vec<HelpSection>,
}

/// A section of a help page: a heading and its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpSection {
    /// The section's heading.
    pub heading: String,
    /// The rows, in order.
    pub rows: Vec<HelpRow>,
}

/// One row of a help section. On a key page: the keys (`S`, `F9, +`), the command's name and
/// its description. On the syntax page: an input example, what it means, and the
/// `input-syntax.md` rule id (`M1`), or an empty string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRow {
    /// The keys, or the typed example.
    pub keys: String,
    /// The command's name, or the meaning of the example.
    pub label: String,
    /// The command's description, or the rule id.
    pub detail: String,
}

/// The syntax reference page (Help ▸ Input syntax; ADR 0021 §9, ADR 0031 §5).
pub fn syntax_page() -> HelpPage {
    todo!("P9.1a: the syntax page")
}

/// `help.context` / `help.keys` / `help.syntax`: enters Help mode (remembering the mode it was
/// opened from, as the palette does) showing `kind`.
pub(crate) fn open(state: &mut crate::AppState, kind: HelpKind) {
    let _ = (state, kind);
    todo!("P9.1a: open")
}

/// `help.close` (`Esc`, `F1`): leaves Help mode, back to the mode it was opened from.
pub(crate) fn close(state: &mut crate::AppState) {
    let _ = state;
    todo!("P9.1a: close")
}
