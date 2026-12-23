//! Files on disk: every file the app writes goes through [`write_atomic`].

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::file::FileError;
use crate::session::Session;

/// Makes every temporary file's name unique within the process.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// How many temporary names to try before giving up: the name is created exclusively, so a
/// taken name — a leftover, or a symlink planted at it — is skipped, not followed.
const MAX_TEMP_ATTEMPTS: u32 = 100_000;

/// Writes `bytes` to `path` atomically: a temporary file in the same directory is created
/// exclusively, written, flushed to disk and renamed over `path`, so `path` holds either its
/// old contents or the new ones, never a part. The rename replaces an existing file, on
/// Windows too, and keeps its permissions. The temporary name is tried again when it is
/// already taken, so a symlink planted where the temporary file would go is never written
/// through. On Unix the directory is synced after
/// the rename so the rename itself is durable. On any error the temporary file is removed
/// and `path` is left as it was.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = parent_dir(path);
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    // The permissions of the file being replaced, so the rename keeps them: a private
    // session file stays private after a save.
    let permissions = std::fs::metadata(path)
        .ok()
        .filter(|meta| meta.is_file())
        .map(|meta| meta.permissions());
    let (temp, mut file) = create_temp_exclusive(dir, &name)?;
    let result = write_and_sync(&mut file, bytes)
        .and_then(|()| match &permissions {
            Some(permissions) => std::fs::set_permissions(&temp, permissions.clone()),
            None => Ok(()),
        })
        .and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    #[cfg(unix)]
    if result.is_ok() {
        sync_dir(dir);
    }
    result
}

/// The directory holding `path`. [`Path::parent`] gives an empty path for a bare file name, which
/// cannot be opened to sync it, so that is `.`.
fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// Creates the temporary file for `name` in `dir` exclusively, and returns its path and open
/// file: `create_new` fails with `AlreadyExists` instead of following a symlink or truncating
/// whatever is at the name, so a taken name — a leftover, or a symlink planted at it — is
/// skipped, not followed, and another name is tried.
fn create_temp_exclusive(dir: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    let mut last_err = None;
    for _ in 0..MAX_TEMP_ATTEMPTS {
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp = dir.join(format!(".{name}.{}.{unique}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => last_err = Some(err),
            Err(err) => return Err(err),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free temporary file name in the target directory",
        )
    }))
}

/// Syncs `dir` so a rename into it is durable. Some filesystems refuse to sync a directory,
/// so an error is ignored: the write itself already succeeded.
#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(dir) = File::open(dir) {
        let _ = dir.sync_all();
    }
}

/// Writes `bytes` to the temporary file and flushes it to disk.
fn write_and_sync(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

/// An I/O error as a [`FileError::Io`]: its message, as a string, so `FileError` stays
/// `Clone + Eq`.
fn io_error(err: io::Error) -> FileError {
    FileError::Io(err.to_string())
}

impl Session {
    /// Saves the session to `path` as its JSON text ([`Session::to_json`]), atomically
    /// ([`write_atomic`]). An I/O error is [`FileError::Io`]; nothing is written when the text
    /// cannot be produced.
    pub fn save_to(&self, path: &Path) -> Result<(), FileError> {
        write_atomic(path, self.to_json()?.as_bytes()).map_err(io_error)
    }

    /// Reads the session file at `path` ([`Session::from_json`]). An I/O error, a missing file
    /// included, is [`FileError::Io`].
    pub fn load_from(path: &Path) -> Result<Session, FileError> {
        let text = std::fs::read_to_string(path).map_err(io_error)?;
        Session::from_json(&text)
    }
}

#[cfg(test)]
mod tests {
    //! The directory that is synced after a write.

    use std::path::Path;

    use super::parent_dir;

    #[test]
    fn a_bare_file_name_is_in_the_current_directory() {
        assert_eq!(parent_dir(Path::new("a.acas")), Path::new("."));
    }

    #[test]
    fn a_longer_path_is_in_its_parent() {
        assert_eq!(parent_dir(Path::new("dir/a.acas")), Path::new("dir"));
    }
}
