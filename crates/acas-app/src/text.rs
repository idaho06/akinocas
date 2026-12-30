//! The fixed text the app itself draws — the welcome screen, the demo panel, the author
//! line's hints and accessible name, the status line's time part and the file dialog's
//! filter names — as the `app-` message ids of [`acas_i18n`]. Each view looks its texts up
//! in the interface language with the English text as the fallback; menus, commands, forms,
//! help pages and the status line's words are other crates' own messages.
//!
//! [`IDS`] lists every id this crate shows, so a catalog is checked for completeness
//! against it.

/// The `app-` message ids this crate shows: every `app-` id of the Spanish catalog except
/// `app-help-keys-in-mode`, which the help pages show.
pub const IDS: &[&str] = &[
    "app-author-append",
    "app-author-line",
    "app-author-replace",
    "app-built-with",
    "app-bundled-fonts",
    "app-compute-time",
    "app-computing",
    "app-demo-all",
    "app-demo-computing",
    "app-demo-next",
    "app-demo-running-all",
    "app-demo-step",
    "app-demo-stop",
    "app-filter-png",
    "app-filter-session",
    "app-filter-svg",
    "app-version",
];
