//! The session: settings and entries in display order (document-model.md §1; ADR 0021 §4).

use std::sync::Arc;

use acas_expr::Expr;
use acas_expr::parser::Entries;

use crate::definitions::Definitions;
use crate::entry::{Body, Entry, EntryId};
use crate::provenance::Provenance;
use crate::settings::SessionSettings;

/// The open document: settings and entries in display order. The entries are shared behind
/// [`Arc`], so cloning a session shares them instead of deep-copying.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    settings: SessionSettings,
    entries: Vec<Arc<Entry>>,
    /// The definitions the entries make, kept up to date on every change.
    definitions: Definitions,
    /// The last id issued (0 = none); the next append issues `last_id + 1`.
    last_id: u64,
}

impl Session {
    /// An empty session with the default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// The session's settings.
    pub fn settings(&self) -> &SessionSettings {
        &self.settings
    }

    /// Replaces the session's settings; the entries are not touched.
    pub fn set_settings(&mut self, settings: SessionSettings) {
        self.settings = settings;
    }

    /// Appends an expression entry at the end and returns its new id.
    pub fn append(&mut self, expr: Expr, input: Option<String>, provenance: Provenance) -> EntryId {
        self.push(Body::Expr(expr), input, provenance)
    }

    /// Appends a comment at the end and returns its new id. The comment takes the next id like
    /// any other entry (ids are shared and never repeat), with no input and authored provenance.
    pub fn append_comment(&mut self, text: String) -> EntryId {
        self.push(Body::Comment(text), None, Provenance::Authored)
    }

    /// Appends one entry and returns its new id.
    fn push(&mut self, body: Body, input: Option<String>, provenance: Provenance) -> EntryId {
        self.last_id += 1;
        let id = EntryId(self.last_id);
        let entry = Arc::new(Entry {
            id,
            body,
            input,
            provenance,
        });
        // appended last, so it is the latest definition of its name
        self.definitions.record(&entry);
        self.entries.push(entry);
        id
    }

    /// The definitions environment: every definition entry, the later one winning (P3.3).
    pub fn definitions(&self) -> &Definitions {
        &self.definitions
    }

    /// All entries in display order (`#1` first).
    pub fn entries(&self) -> &[Arc<Entry>] {
        &self.entries
    }

    /// The entry with this id, if it exists.
    pub fn get(&self, id: EntryId) -> Option<&Entry> {
        self.entries.get(self.index_of(id)?).map(Arc::as_ref)
    }

    /// The entry shown as `#n` (1-based position), if it exists.
    pub fn by_position(&self, n: usize) -> Option<&Entry> {
        self.entries.get(n.checked_sub(1)?).map(Arc::as_ref)
    }

    /// The 1-based position (`n` of `#n`) of the entry with this id, if it exists.
    pub fn position_of(&self, id: EntryId) -> Option<usize> {
        self.index_of(id).map(|i| i + 1)
    }

    /// The index of the entry with this id in `entries`, if it exists.
    fn index_of(&self, id: EntryId) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    /// The entries' expressions by position, for `#n` references on the author line (S4).
    /// Comments count as positions but have no value, so `#n` on a comment is an unknown entry.
    pub fn parse_entries(&self) -> Entries {
        let mut entries = Entries::new();
        for (i, entry) in self.entries.iter().enumerate() {
            if let Some(expr) = entry.expr() {
                entries.insert(i + 1, expr.clone());
            }
        }
        entries
    }

    /// The status-line origin text of the entry with this id (interaction.md §1), or `None` if
    /// the id is not in the session. `name` maps a command id to its display name. An authored
    /// entry (a typed expression or a comment) reads `typed`; a command reads its name followed
    /// by its inputs' current positions, `#n` joined by `", "` — `#?` for an input no longer in
    /// the session, and the first input primed when the command ran on a selection (ADR 0021
    /// §1), for example `Simplify(#2')`.
    pub fn origin_text(&self, id: EntryId, name: impl Fn(&str) -> &str) -> Option<String> {
        let entry = self.get(id)?;
        match &entry.provenance {
            Provenance::Authored => Some("typed".to_string()),
            Provenance::Command {
                command,
                inputs,
                selection,
                ..
            } => {
                let primed = selection.is_some();
                let inputs = inputs
                    .iter()
                    .enumerate()
                    .map(|(i, input)| self.input_text(*input, primed && i == 0))
                    .collect::<Vec<_>>()
                    .join(", ");
                Some(format!("{}({})", name(command), inputs))
            }
        }
    }

    /// One input's text in [`Session::origin_text`]: its current position `#n`, or `#?` if it is
    /// no longer in the session, primed with `'` when the command ran on a selection.
    fn input_text(&self, id: EntryId, primed: bool) -> String {
        let mut text = match self.position_of(id) {
            Some(n) => format!("#{n}"),
            None => "#?".to_string(),
        };
        if primed {
            text.push('\'');
        }
        text
    }
}
