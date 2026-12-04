//! The undo and redo history (implementation-plan P3.6; document-model.md §2.6): one snapshot
//! of the entries and settings per successful change, capped at [`UNDO_LIMIT`] steps.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::entry::Entry;
use crate::settings::SessionSettings;

/// The maximum number of undo steps kept; when a new step would exceed it, the oldest one is
/// dropped.
pub const UNDO_LIMIT: usize = 500;

/// One recorded state of the session: the entries and the settings. The entries are shared
/// behind [`Arc`], so a snapshot shares them instead of deep-copying. The definitions are not
/// stored; they are rebuilt from the entries on restore.
#[derive(Clone, Debug, Default)]
pub(crate) struct Snapshot {
    /// The entries in display order at the time of the snapshot.
    pub(crate) entries: Vec<Arc<Entry>>,
    /// The settings at the time of the snapshot.
    pub(crate) settings: SessionSettings,
}

/// The undo/redo history: the snapshots of past states, the newest undo step last.
#[derive(Clone, Debug, Default)]
pub(crate) struct UndoStack {
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
}

impl UndoStack {
    /// Records a state before a change: it becomes the newest undo step, the redo stack is
    /// cleared (a new change makes the redo steps unreachable), and the oldest step is dropped
    /// beyond [`UNDO_LIMIT`].
    pub(crate) fn record(&mut self, snapshot: Snapshot) {
        self.push_undo(snapshot);
        self.redo.clear();
    }

    /// Pushes a state back onto the undo stack (after a redo), dropping the oldest step beyond
    /// [`UNDO_LIMIT`].
    pub(crate) fn push_undo(&mut self, snapshot: Snapshot) {
        self.undo.push_back(snapshot);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.pop_front();
        }
    }

    /// Pushes a state onto the redo stack.
    pub(crate) fn push_redo(&mut self, snapshot: Snapshot) {
        self.redo.push(snapshot);
    }

    /// Takes the newest undo step, if there is one.
    pub(crate) fn pop_undo(&mut self) -> Option<Snapshot> {
        self.undo.pop_back()
    }

    /// Takes the newest redo step, if there is one.
    pub(crate) fn pop_redo(&mut self) -> Option<Snapshot> {
        self.redo.pop()
    }

    /// Whether there is a step to undo to.
    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is a step to redo to.
    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}
