//! The AkinoCAS session: an ordered list of entries — expressions and comments — with stable
//! ids (document-model.md).
//!
//! It holds the entries, which can be appended and looked up by id or by position, the parser's
//! view of them for `#n` references, the session settings (P3.1) and the status-line origin
//! text of an entry (P3.2).

mod entry;
mod provenance;
mod session;
mod settings;

pub use entry::{Body, Entry, EntryId, EntryKind};
pub use provenance::{ArgValue, Provenance};
pub use session::Session;
pub use settings::{AngleUnit, Domain, SessionSettings};
