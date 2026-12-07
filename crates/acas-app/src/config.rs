//! The config directory (implementation-plan P8.2b; ADR 0009, ADR 0026, ADR 0029 §8–§9,
//! §12, §16): `preferences.toml`, `keymap.toml` and `recent.toml`.
//!
//! - A missing directory or file gives the defaults with no issue.
//! - `preferences.toml` is read with [`acas_commands::Preferences::from_toml`]; its issues are
//!   returned as they are. An unknown `math_font` (not one of `MathFont::bundled()`'s names)
//!   keeps the default font and adds the issue `preferences: math_font: unknown font "<name>"`.
//! - `keymap.toml` is merged over the registry's defaults with `KeyMap::merge`; each
//!   `KeymapIssue` becomes the issue `keymap: <issue>`.
//! - `recent.toml` holds `files = ["<path>", …]`, newest first. An unreadable file gives an
//!   empty list.
//! - Writing creates the directory when it is missing and goes through
//!   `acas_session::write_atomic`; an error is returned as its message.
//! - Tests use [`ConfigDir::at`] with a temporary directory; no test touches the real one.

use std::path::{Path, PathBuf};

use acas_commands::{Preferences, Registry};
use acas_keys::KeyMap;

/// The preferences file's name.
pub const PREFERENCES: &str = "preferences.toml";
/// The key map file's name.
pub const KEYMAP: &str = "keymap.toml";
/// The recent-file list's name.
pub const RECENT: &str = "recent.toml";

/// Where the app keeps its config files; `None` keeps nothing (reads give the defaults, writes
/// do nothing).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigDir {
    dir: Option<PathBuf>,
}

impl ConfigDir {
    /// The platform's config directory for AkinoCAS (`~/.config/akinocas` on Linux,
    /// `%APPDATA%\akinocas\config` on Windows; the `directories` crate), or none.
    pub fn platform() -> Self {
        todo!("P8.2b")
    }

    /// The config files in `dir`.
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        let _ = dir.into();
        todo!("P8.2b")
    }

    /// No config directory.
    pub fn none() -> Self {
        Self::default()
    }

    /// The directory, if any.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Reads `preferences.toml` (see the module docs).
    pub fn load_preferences(&self) -> (Preferences, Vec<String>) {
        todo!("P8.2b")
    }

    /// Writes `preferences.toml`.
    pub fn save_preferences(&self, prefs: &Preferences) -> Result<(), String> {
        let _ = prefs;
        todo!("P8.2b")
    }

    /// Reads `keymap.toml` over `registry`'s default keys (see the module docs).
    pub fn load_keymap(&self, registry: &Registry) -> (KeyMap, Vec<String>) {
        let _ = registry;
        todo!("P8.2b")
    }

    /// Reads `recent.toml`.
    pub fn load_recent(&self) -> Vec<PathBuf> {
        todo!("P8.2b")
    }

    /// Writes `recent.toml`.
    pub fn save_recent(&self, recent: &[PathBuf]) -> Result<(), String> {
        let _ = recent;
        todo!("P8.2b")
    }
}
