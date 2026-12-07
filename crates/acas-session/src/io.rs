//! Files on disk (implementation-plan P8.1a; ADR 0029 §16; document-model.md §4): every file
//! the app writes goes through [`write_atomic`].

use std::io;
use std::path::Path;

use crate::file::FileError;
use crate::session::Session;

/// Writes `bytes` to `path` atomically: a temporary file in the same directory is written,
/// flushed to disk and renamed over `path`, so `path` holds either its old contents or the new
/// ones, never a part. The rename replaces an existing file, on Windows too. On any error the
/// temporary file is removed and `path` is left as it was.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let _ = (path, bytes);
    todo!("P8.1a")
}

impl Session {
    /// Saves the session to `path` as its JSON text ([`Session::to_json`]), atomically
    /// ([`write_atomic`]). An I/O error is [`FileError::Io`].
    pub fn save_to(&self, path: &Path) -> Result<(), FileError> {
        let _ = path;
        todo!("P8.1a")
    }

    /// Reads the session file at `path` ([`Session::from_json`]). An I/O error, a missing file
    /// included, is [`FileError::Io`].
    pub fn load_from(path: &Path) -> Result<Session, FileError> {
        let _ = path;
        todo!("P8.1a")
    }
}
