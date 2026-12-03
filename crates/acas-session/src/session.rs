//! Entries and the session (document-model.md §1; ADR 0021 §4).

use acas_expr::parser::Entries;
use acas_expr::{Expr, Path};

/// The stable id of an entry. Ids start at 1, increase by one per appended entry and are never
/// reused, so they survive insertions and deletions (unlike the positional `#n`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub u64);

/// How an entry was produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Provenance {
    /// Typed on the author line.
    Authored,
    /// The result of a command.
    Command {
        /// The command id, for example `"algebra.simplify"`.
        command: String,
        /// The entries the command read.
        inputs: Vec<EntryId>,
        /// The selected subexpression of the input, if the command ran on a part.
        selection: Option<Path>,
    },
}

/// One line of the algebra window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Stable id.
    pub id: EntryId,
    /// The expression (canonical meaning; the input text is never re-parsed, C4).
    pub expr: Expr,
    /// The text the user typed, if the entry was typed.
    pub input: Option<String>,
    /// How the entry was produced.
    pub provenance: Provenance,
}

/// The open document: entries in display order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    entries: Vec<Entry>,
    next_id: u64,
}

impl Session {
    /// An empty session.
    pub fn new() -> Self {
        todo!()
    }

    /// Appends an entry at the end and returns its new id.
    pub fn append(&mut self, expr: Expr, input: Option<String>, provenance: Provenance) -> EntryId {
        let _ = (expr, input, provenance);
        todo!()
    }

    /// All entries in display order (`#1` first).
    pub fn entries(&self) -> &[Entry] {
        todo!()
    }

    /// The entry with this id, if it exists.
    pub fn get(&self, id: EntryId) -> Option<&Entry> {
        let _ = id;
        todo!()
    }

    /// The entry shown as `#n` (1-based position), if it exists.
    pub fn by_position(&self, n: usize) -> Option<&Entry> {
        let _ = n;
        todo!()
    }

    /// The 1-based position (`n` of `#n`) of the entry with this id, if it exists.
    pub fn position_of(&self, id: EntryId) -> Option<usize> {
        let _ = id;
        todo!()
    }

    /// The entries' expressions by position, for `#n` references on the author line (S4).
    pub fn parse_entries(&self) -> Entries {
        todo!()
    }
}
