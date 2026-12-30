//! The config directory: the preferences file, the key map file and the recent-files file.
//!
//! - A missing directory or file gives the defaults with no issue.
//! - The preferences file is read with [`acas_commands::Preferences::from_toml`]; its issues are
//!   returned as they are. An unknown `math_font` (not one of `MathFont::bundled()`'s names)
//!   keeps the default font and adds the issue `preferences: math_font: unknown font "<name>"`.
//! - The key map file is merged over the registry's defaults with `KeyMap::merge`; each
//!   `KeymapIssue` becomes the issue `keymap: <issue>`.
//! - The recent-files file holds `files = ["<path>", …]`, newest first. An unreadable
//!   file gives an empty list.
//! - Writing creates the directory when it is missing and goes through
//!   `acas_session::write_atomic`; an error is returned as its message.
//! - Tests use [`ConfigDir::at`] with a temporary directory; no test touches the real one.

use acas_i18n::Lang;
use std::io;
use std::path::{Path, PathBuf};

use acas_commands::{Preferences, Registry};
use acas_keys::KeyMap;
use acas_render::MathFont;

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
        Self {
            dir: directories::ProjectDirs::from("", "", "akinocas")
                .map(|dirs| dirs.config_dir().to_path_buf()),
        }
    }

    /// The config files in `dir`.
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: Some(dir.into()),
        }
    }

    /// No config directory.
    pub fn none() -> Self {
        Self::default()
    }

    /// The directory, if any.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Reads `name` from the config directory: `None` when there is no directory or no such
    /// file, `Some(Err)` for another read error.
    fn read(&self, name: &str) -> Option<io::Result<String>> {
        let dir = self.dir.as_ref()?;
        match std::fs::read_to_string(dir.join(name)) {
            Ok(text) => Some(Ok(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => Some(Err(error)),
        }
    }

    /// Writes `name` into the config directory, creating it when missing; no directory means
    /// nothing is written. An error is returned as its message.
    fn write(&self, name: &str, text: &str) -> Result<(), String> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        acas_session::write_atomic(&dir.join(name), text.as_bytes())
            .map_err(|error| error.to_string())
    }

    /// Reads the preferences file (see the module docs).
    pub fn load_preferences(&self) -> (Preferences, Vec<String>) {
        let text = match self.read(PREFERENCES) {
            Some(Ok(text)) => text,
            None => return (Preferences::default(), Vec::new()),
            Some(Err(error)) => {
                return (
                    Preferences::default(),
                    vec![format!("preferences: {error}")],
                );
            }
        };
        let (mut prefs, mut issues) = Preferences::from_toml(&text);
        if MathFont::by_name(&prefs.math_font).is_none() {
            issues.push(format!(
                "preferences: math_font: unknown font {:?}",
                prefs.math_font
            ));
            prefs.math_font = Preferences::default().math_font;
        }
        (prefs, issues)
    }

    /// Writes the preferences file.
    pub fn save_preferences(&self, prefs: &Preferences) -> Result<(), String> {
        self.write(PREFERENCES, &prefs.to_toml())
    }

    /// Reads the key map file over `registry`'s default keys (see the module docs).
    pub fn load_keymap(&self, registry: &Registry) -> (KeyMap, Vec<String>) {
        let Some(Ok(text)) = self.read(KEYMAP) else {
            return (KeyMap::defaults(registry), Vec::new());
        };
        let (keymap, issues) = KeyMap::merge(registry, &text);
        (
            keymap,
            issues
                .iter()
                .map(|issue| format!("keymap: {issue}"))
                .collect(),
        )
    }

    /// Reads the recent-files file.
    pub fn load_recent(&self) -> Vec<PathBuf> {
        let Some(Ok(text)) = self.read(RECENT) else {
            return Vec::new();
        };
        let Ok(table) = text.parse::<toml::Table>() else {
            return Vec::new();
        };
        let Some(files) = table.get("files").and_then(toml::Value::as_array) else {
            return Vec::new();
        };
        files
            .iter()
            .filter_map(|file| file.as_str().map(PathBuf::from))
            .collect()
    }

    /// Writes the recent-files file.
    pub fn save_recent(&self, recent: &[PathBuf]) -> Result<(), String> {
        let files: Vec<toml::Value> = recent
            .iter()
            .map(|path| toml::Value::String(path.display().to_string()))
            .collect();
        let mut table = toml::Table::new();
        table.insert("files".to_owned(), toml::Value::Array(files));
        let text = toml::to_string(&table).map_err(|error| error.to_string())?;
        self.write(RECENT, &text)
    }
}

/// `preferences: <reason>` in `lang`, the status line's issue for the preferences file.
pub(crate) fn preferences_issue(lang: Lang, reason: &str) -> String {
    acas_i18n::format_or(
        lang,
        "msg-preferences-failed",
        &[("reason", reason)],
        &format!("preferences: {reason}"),
    )
}
