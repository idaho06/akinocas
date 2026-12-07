//! Edit errors: why changing the session's entries failed (implementation-plan P3.5).

use crate::entry::EntryId;

/// A refused edit of the session's entries. On any error the session is left unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    /// There is no position `#n`: positions run from 1 to the number of entries (plus one for
    /// an insertion at the end).
    #[error("no entry position #{0}")]
    NoSuchPosition(usize),
    /// There is no entry with this id: it was never issued, or its entry was deleted.
    #[error("no entry with id {0:?}")]
    NoSuchEntry(EntryId),
    /// The entry is an expression, not a comment; entries are snapshots, so only a comment's
    /// text can be edited.
    #[error("entry {0:?} is not a comment; entries are snapshots")]
    NotAComment(EntryId),
    /// There is no curve at this 0-based index in the plot.
    #[error("no curve {0} in the plot")]
    NoSuchCurve(usize),
}
