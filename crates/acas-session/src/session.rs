//! The session: settings and entries in display order (document-model.md §1; ADR 0021 §4).

use std::sync::Arc;

use acas_expr::Expr;
use acas_expr::parser::{EntryLookup, ParseContext};

use crate::definitions::Definitions;
use crate::entry::{Body, Entry, EntryId};
use crate::error::EditError;
use crate::provenance::Provenance;
use crate::settings::SessionSettings;
use crate::undo::{Snapshot, UndoStack};

/// The open document: settings and entries in display order. The entries are shared behind
/// [`Arc`], so cloning a session shares them instead of deep-copying. Every successful change is
/// recorded in an undo history of at most [`crate::UNDO_LIMIT`] steps, so [`Session::undo`] and
/// [`Session::redo`] can step back and forth through the changes; the history is not part of
/// equality.
#[derive(Clone, Debug, Default)]
pub struct Session {
    settings: SessionSettings,
    entries: Vec<Arc<Entry>>,
    /// The definitions the entries make, kept up to date on every change.
    definitions: Definitions,
    /// The last id issued (0 = none); the next entry issues `last_id + 1`.
    last_id: u64,
    /// The undo/redo history of snapshots (P3.6).
    history: UndoStack,
}

/// Two sessions are equal when their documents are: the settings and the entries in display
/// order. The history, the id counter and the cached definitions are not compared.
impl PartialEq for Session {
    fn eq(&self, other: &Self) -> bool {
        self.settings == other.settings && self.entries == other.entries
    }
}

impl Eq for Session {}

impl Session {
    /// An empty session with the default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a session from already-built parts, as loading a file does (P3.7): the
    /// definitions are rebuilt from the entries and the history starts empty. `last_id` is
    /// the highest id in use, so the next entry gets a fresh one.
    pub(crate) fn from_parts(
        settings: SessionSettings,
        entries: Vec<Arc<Entry>>,
        last_id: u64,
    ) -> Self {
        let mut session = Self {
            settings,
            entries,
            definitions: Definitions::default(),
            last_id,
            history: UndoStack::default(),
        };
        session.rebuild_definitions();
        session
    }

    /// The session's settings.
    pub fn settings(&self) -> &SessionSettings {
        &self.settings
    }

    /// Replaces the session's settings; the entries are not touched. The previous settings are
    /// recorded as an undo step.
    pub fn set_settings(&mut self, settings: SessionSettings) {
        self.checkpoint();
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

    /// Appends one entry and returns its new id. The state before the append is recorded as an
    /// undo step.
    fn push(&mut self, body: Body, input: Option<String>, provenance: Provenance) -> EntryId {
        self.checkpoint();
        let entry = self.new_entry(body, input, provenance);
        let id = entry.id;
        // appended last, so it is the latest definition of its name
        self.definitions.record(&entry);
        self.entries.push(entry);
        id
    }

    /// Issues the next id (never reused) and builds the entry holding it.
    fn new_entry(
        &mut self,
        body: Body,
        input: Option<String>,
        provenance: Provenance,
    ) -> Arc<Entry> {
        self.last_id += 1;
        Arc::new(Entry {
            id: EntryId(self.last_id),
            body,
            input,
            provenance,
        })
    }

    /// Inserts an expression entry at position `n` (1-based, `1..=len+1`; len+1 appends): the
    /// new entry becomes `#n` and the entries from `#n` on shift one place down. Returns a
    /// fresh id, never a reused one. On [`EditError::NoSuchPosition`] nothing changes. The
    /// definitions are rebuilt, so an inserted definition does not win over a later one.
    pub fn insert_at(
        &mut self,
        n: usize,
        expr: Expr,
        input: Option<String>,
        provenance: Provenance,
    ) -> Result<EntryId, EditError> {
        self.insert_entry_at(n, Body::Expr(expr), input, provenance)
    }

    /// Inserts a comment at position `n` (1-based), like [`Session::insert_at`]: no input and
    /// authored provenance.
    pub fn insert_comment_at(&mut self, n: usize, text: String) -> Result<EntryId, EditError> {
        self.insert_entry_at(n, Body::Comment(text), None, Provenance::Authored)
    }

    /// Inserts one entry at position `n` (1-based, `1..=len+1`) and returns its new id; on
    /// error nothing changes, not even the id counter. The definitions are rebuilt in the new
    /// display order.
    fn insert_entry_at(
        &mut self,
        n: usize,
        body: Body,
        input: Option<String>,
        provenance: Provenance,
    ) -> Result<EntryId, EditError> {
        if n == 0 || n > self.entries.len() + 1 {
            return Err(EditError::NoSuchPosition(n));
        }
        self.checkpoint();
        let entry = self.new_entry(body, input, provenance);
        let id = entry.id;
        self.entries.insert(n - 1, entry);
        self.rebuild_definitions();
        Ok(id)
    }

    /// Removes the entry with this id and returns it: later entries shift up one place (their
    /// `#n` decreases by one), the id is never reused, and the definitions are rebuilt — a
    /// deleted definition disappears and an earlier one of the same name comes back. On
    /// [`EditError::NoSuchEntry`] nothing changes.
    pub fn delete(&mut self, id: EntryId) -> Result<Arc<Entry>, EditError> {
        let Some(index) = self.index_of(id) else {
            return Err(EditError::NoSuchEntry(id));
        };
        self.checkpoint();
        let entry = self.entries.remove(index);
        self.rebuild_definitions();
        Ok(entry)
    }

    /// Moves the entry with this id to position `n` (1-based, `1..=len`); the other entries
    /// keep their relative order. The id is checked first, then the position; on either error
    /// nothing changes. The definitions are rebuilt, so the later position wins.
    pub fn move_to(&mut self, id: EntryId, n: usize) -> Result<(), EditError> {
        let Some(index) = self.index_of(id) else {
            return Err(EditError::NoSuchEntry(id));
        };
        if n == 0 || n > self.entries.len() {
            return Err(EditError::NoSuchPosition(n));
        }
        self.checkpoint();
        let entry = self.entries.remove(index);
        self.entries.insert(n - 1, entry);
        self.rebuild_definitions();
        Ok(())
    }

    /// Replaces a comment's text with a new snapshot behind a new [`Arc`], keeping its id,
    /// input, provenance and position. On [`EditError::NoSuchEntry`] or
    /// [`EditError::NotAComment`] (an expression entry) nothing changes.
    pub fn edit_comment(&mut self, id: EntryId, text: String) -> Result<(), EditError> {
        let Some(index) = self.index_of(id) else {
            return Err(EditError::NoSuchEntry(id));
        };
        let entry = {
            let old = &self.entries[index];
            if !matches!(old.body, Body::Comment(_)) {
                return Err(EditError::NotAComment(id));
            }
            Arc::new(Entry {
                id,
                body: Body::Comment(text),
                input: old.input.clone(),
                provenance: old.provenance.clone(),
            })
        };
        self.checkpoint();
        self.entries[index] = entry;
        Ok(())
    }

    /// Replaces the whole session with `other` (what loading a file does, P3.7): the current
    /// state is recorded as an undo step, then `other`'s settings and entries are taken and the
    /// definitions rebuilt. The id counter becomes the maximum of both, so ids stay unique
    /// across the old document (reachable again by an undo) and the new one. `other`'s own
    /// history is discarded.
    pub fn replace_all(&mut self, other: Session) {
        self.checkpoint();
        self.settings = other.settings;
        self.entries = other.entries;
        self.last_id = self.last_id.max(other.last_id);
        self.rebuild_definitions();
    }

    /// Undoes the last change: the current state goes onto the redo stack and the newest undo
    /// snapshot is restored (entries and settings, the definitions rebuilt). The id counter is
    /// not lowered, so no id is ever reissued. Returns whether there was a step to undo.
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.history.pop_undo() else {
            return false;
        };
        self.history.push_redo(self.snapshot());
        self.restore(snapshot);
        true
    }

    /// Redoes the last undone change: the current state goes back onto the undo stack and the
    /// newest redo snapshot is restored, like [`Session::undo`]. Returns whether there was a
    /// step to redo.
    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.history.pop_redo() else {
            return false;
        };
        self.history.push_undo(self.snapshot());
        self.restore(snapshot);
        true
    }

    /// Whether there is a change to undo.
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether there is an undone change to redo.
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Records the current state (entries + settings) as an undo step and clears the redo
    /// stack. Called after an edit has been validated, before it is applied, so a refused edit
    /// records nothing.
    fn checkpoint(&mut self) {
        self.history.record(self.snapshot());
    }

    /// The current state as a snapshot (the entries are shared, not deep-copied).
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            entries: self.entries.clone(),
            settings: self.settings.clone(),
        }
    }

    /// Restores a snapshot: entries and settings, the definitions rebuilt. The id counter is
    /// untouched, so undo and redo never lower it.
    fn restore(&mut self, snapshot: Snapshot) {
        self.entries = snapshot.entries;
        self.settings = snapshot.settings;
        self.rebuild_definitions();
    }

    /// Rebuilds the definitions environment from the entries in display order (document-model
    /// §2.2): the later definition of a name wins.
    fn rebuild_definitions(&mut self) {
        self.definitions = Definitions::from_entries(self.entries.iter().map(Arc::as_ref));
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

    /// The context to parse author-line input in (P3.4): the settings' modes, the names the
    /// definitions introduce and the entries for `#n`, all borrowed from the session.
    pub fn parse_context(&self) -> ParseContext<'_> {
        ParseContext {
            input_mode: self.settings.input_mode,
            implicit_mul: self.settings.implicit_mul,
            user_names: self.definitions.user_names(),
            entries: self,
        }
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

/// `#n` on the author line (S4): the expression at position `n`. Comments count as positions but
/// have no value, so `#n` on a comment is an unknown entry.
impl EntryLookup for Session {
    fn entry(&self, n: usize) -> Option<&Expr> {
        self.by_position(n)?.expr()
    }

    fn entry_range(&self) -> Option<(usize, usize)> {
        let has_value = |e: &Arc<Entry>| e.expr().is_some();
        let first = self.entries.iter().position(has_value)? + 1;
        let last = self.entries.iter().rposition(has_value)? + 1;
        Some((first, last))
    }
}
