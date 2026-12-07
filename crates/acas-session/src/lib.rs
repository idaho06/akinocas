//! The AkinoCAS session: an ordered list of entries — expressions and comments — with stable
//! ids (document-model.md).
//!
//! It holds the entries, which can be appended and looked up by id or by position, the parser's
//! view of them for `#n` references, the session settings (P3.1), the status-line origin text
//! of an entry (P3.2) and the definitions environment (P3.3).

mod definitions;
mod entry;
mod error;
mod file;
mod io;
mod plot;
mod provenance;
mod session;
mod settings;
mod undo;

pub use definitions::{Definition, Definitions};
pub use entry::{Body, Entry, EntryId, EntryKind};
pub use error::EditError;
pub use file::{FORMAT_VERSION, FileError, MAX_ENTRY_ID, migrate};
pub use io::write_atomic;
pub use plot::{Curve, PanePlace, PlotView};
pub use provenance::{ArgValue, Provenance};
pub use session::Session;
pub use settings::{AngleUnit, Domain, SessionSettings};
pub use undo::UNDO_LIMIT;
