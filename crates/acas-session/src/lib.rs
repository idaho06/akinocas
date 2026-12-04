//! The AkinoCAS session: an ordered list of entries with stable ids (document-model.md).
//!
//! It holds the entries, which can be appended and looked up by id or by position, the parser's
//! view of them for `#n` references, and the session settings (P3.1).

mod session;
mod settings;

pub use session::{Entry, EntryId, Provenance, Session};
pub use settings::{AngleUnit, Domain, SessionSettings};
