//! The undo and redo history (implementation-plan P3.6; document-model.md §2.6): one snapshot
//! of the document per successful change, capped at [`UNDO_LIMIT`] steps.

use std::collections::VecDeque;

use crate::session::Document;

/// The maximum number of undo steps kept; when a new step would exceed it, the oldest one is
/// dropped.
pub const UNDO_LIMIT: usize = 500;

/// The undo/redo history: past documents, the newest undo step last. A document shares its
/// entries behind `Arc`, so a snapshot is cheap.
#[derive(Clone, Debug, Default)]
pub(crate) struct UndoStack {
    undo: VecDeque<Document>,
    redo: Vec<Document>,
}

impl UndoStack {
    /// Records the document as it was before a change; a new change makes the redo steps
    /// unreachable, so they are dropped.
    pub(crate) fn record(&mut self, before: Document) {
        self.push_undo(before);
        self.redo.clear();
    }

    /// Steps back: returns the newest undo step and keeps `current` for a redo.
    pub(crate) fn undo(&mut self, current: Document) -> Option<Document> {
        let previous = self.undo.pop_back()?;
        self.redo.push(current);
        Some(previous)
    }

    /// Steps forward again: returns the newest redo step and keeps `current` for an undo.
    pub(crate) fn redo(&mut self, current: Document) -> Option<Document> {
        let next = self.redo.pop()?;
        self.push_undo(current);
        Some(next)
    }

    /// Whether there is a step to undo.
    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is a step to redo.
    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Pushes an undo step, dropping the oldest beyond [`UNDO_LIMIT`].
    fn push_undo(&mut self, document: Document) {
        self.undo.push_back(document);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.pop_front();
        }
    }
}
