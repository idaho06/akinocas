//! The AkinoCAS session: an ordered list of entries — expressions and comments — with stable
//! ids.
//!
//! It holds the entries, which can be appended and looked up by id or by position, the parser's
//! view of them for `#n` references, the session settings, the status-line origin text
//! of an entry and the definitions environment.

mod comment;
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

pub use comment::{
    CommentAlign, CommentDoc, CommentSize, CommentSpan, comment_edit_line, comment_line,
    comment_typed, parse_comment, plain_comment,
};
pub use definitions::{Definition, Definitions};
pub use entry::{Body, Entry, EntryId, EntryKind};
pub use error::EditError;
pub use file::{
    FORMAT_VERSION, FileError, LoadPart, LoadProblem, MAX_ENTRY_ID, Unreadable, migrate,
};
pub use io::write_atomic;
pub use plot::{Curve, MAX_DISCRETE, MIN_DISCRETE, PanePlace, PlotView};
pub use provenance::{ArgValue, Provenance};
pub use session::Session;
pub use settings::{
    AngleUnit, Domain, MAX_DIGITS, MAX_RADIX, MIN_DIGITS, MIN_RADIX, Precision, SessionSettings,
};
pub use undo::UNDO_LIMIT;
