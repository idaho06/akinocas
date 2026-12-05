//! The app state `update()` changes (architecture rule 3; ADR 0026 §5): egui-free, so the whole
//! app logic is unit-tested.

use acas_session::{EntryId, Session};

use crate::registry::Registry;
use crate::run::Pending;
use crate::spec::Mode;

/// Everything the app shows and changes, apart from the widgets' own state.
#[derive(Debug, Default)]
pub struct AppState {
    /// The session: entries, settings, definitions, undo.
    pub session: Session,
    /// The current mode; the key machine reads it before each event.
    pub mode: Mode,
    /// The highlighted entry, if any.
    pub highlight: Option<EntryId>,
    /// The author line's text; its text field edits it directly.
    pub author: String,
    /// A status-line message (an error, a refusal, a note), shown until the next command.
    pub message: Option<String>,
    /// The next engine job's id; `run.rs` owns the counter (ADR 0026 §3).
    pub(crate) next_job: u64,
    /// The pending engine job, if one is running; a newer job replaces it (ADR 0026 §3).
    pub(crate) pending: Option<Pending>,
}

impl AppState {
    /// An empty session in Home mode.
    pub fn new() -> Self {
        Self::default()
    }

    /// The highlighted entry's position (`n` of `#n`), if any.
    pub fn highlighted_position(&self) -> Option<usize> {
        self.highlight.and_then(|id| self.session.position_of(id))
    }

    /// The status line's text: the message if there is one, else the highlighted entry's
    /// origin with the registry's display names (`typed`, `Simplify(#3)`), else empty.
    pub fn status_text(&self, registry: &Registry) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        self.highlight
            .and_then(|id| {
                self.session
                    .origin_text(id, |c| registry.display_name(c).to_string())
            })
            .unwrap_or_default()
    }
}
