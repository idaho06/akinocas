//! The AkinoCAS session: an ordered list of entries with stable ids (document-model.md).
//!
//! Phase 2 (P2.1) holds only what the walking skeleton needs: append entries, look them up by id
//! or by position, and hand the parser the entries for `#n` references.

mod session;

pub use session::{Entry, EntryId, Provenance, Session};
