//! The status line (P2.9): the bottom-most panel, below the author line, showing the pending
//! message or the highlighted entry's origin (interaction.md §1).

use acas_session::{Entry, Provenance, Session};
use eframe::egui;

/// The command id of the hard-wired `S` key, recorded in its results' provenance (temporary
/// until the Phase 5 command registry).
pub(crate) const SIMPLIFY_COMMAND: &str = "algebra.simplify";

/// Draws the status line into `ui`: one label with `text`.
pub(crate) fn show(text: &str, ui: &mut egui::Ui) {
    ui.label(text);
}

/// The origin of `entry` for the status line: `typed`, or the command's display name followed by
/// the inputs' positions, for example `Simplify(#1)`; an input no longer in the session shows as
/// `#?`.
pub(crate) fn origin_text(session: &Session, entry: &Entry) -> String {
    match &entry.provenance {
        Provenance::Authored => "typed".to_string(),
        Provenance::Command {
            command, inputs, ..
        } => {
            let inputs = inputs
                .iter()
                .map(|id| match session.position_of(*id) {
                    Some(n) => format!("#{n}"),
                    None => "#?".to_string(),
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("{}({})", display_name(command), inputs)
        }
    }
}

/// The display name of a command id: `algebra.simplify` → `Simplify`; any other id is shown as
/// itself.
fn display_name(command: &str) -> &str {
    match command {
        SIMPLIFY_COMMAND => "Simplify",
        other => other,
    }
}
