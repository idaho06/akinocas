//! The status line (P2.9): the bottom-most panel, below the author line, showing the pending
//! message or the highlighted entry's origin (interaction.md §1).

use acas_session::{Entry, Session};
use eframe::egui;

/// The command id of the hard-wired `S` key, recorded in its results' provenance (temporary
/// until the Phase 5 command registry).
pub(crate) const SIMPLIFY_COMMAND: &str = "algebra.simplify";

/// Draws the status line into `ui`: one label with `text`.
pub(crate) fn show(text: &str, ui: &mut egui::Ui) {
    ui.label(text);
}

/// The origin of `entry` for the status line, from the session: `typed`, or the command's
/// display name followed by the inputs' positions, for example `Simplify(#1)` (the session
/// builds the text; the registry that owns the names arrives in Phase 5).
pub(crate) fn origin_text(session: &Session, entry: &Entry) -> String {
    session
        .origin_text(entry.id, display_name)
        .unwrap_or_default()
}

/// The display name of a command id: `algebra.simplify` → `Simplify`; any other id is shown as
/// itself.
fn display_name(command: &str) -> String {
    match command {
        SIMPLIFY_COMMAND => "Simplify",
        other => other,
    }
    .to_string()
}
