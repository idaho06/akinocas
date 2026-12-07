//! Files on disk (implementation-plan P8.1a; ADR 0029 §16; document-model.md §4): every file
//! the app writes goes through [`write_atomic`].

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::file::FileError;
use crate::session::Session;

/// Makes every temporary file's name unique within the process.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` to `path` atomically: a temporary file in the same directory is written,
/// flushed to disk and renamed over `path`, so `path` holds either its old contents or the new
/// ones, never a part. The rename replaces an existing file, on Windows too. On any error the
/// temporary file is removed and `path` is left as it was.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(path);
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(".{name}.{}.{unique}.tmp", std::process::id()));
    let mut file = File::create(&temp)?;
    let result = write_and_sync(&mut file, bytes).and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Writes `bytes` to the temporary file and flushes it to disk.
fn write_and_sync(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

/// An I/O error as a [`FileError::Io`]: its message, as a string, so `FileError` stays
/// `Clone + Eq` (ADR 0029 §16).
fn io_error(err: io::Error) -> FileError {
    FileError::Io(err.to_string())
}

impl Session {
    /// Saves the session to `path` as its JSON text ([`Session::to_json`]), atomically
    /// ([`write_atomic`]). An I/O error is [`FileError::Io`].
    pub fn save_to(&self, path: &Path) -> Result<(), FileError> {
        write_atomic(path, self.to_json().as_bytes()).map_err(io_error)
    }

    /// Reads the session file at `path` ([`Session::from_json`]). An I/O error, a missing file
    /// included, is [`FileError::Io`].
    pub fn load_from(path: &Path) -> Result<Session, FileError> {
        let text = std::fs::read_to_string(path).map_err(io_error)?;
        Session::from_json(&text)
    }
}
