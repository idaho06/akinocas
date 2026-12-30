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

use acas_commands::{CommandId, Mode, Preferences, Registry};
use acas_keys::{ChordError, KeyMap, KeymapIssue};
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
        self.load_preferences_in(Lang::En)
    }

    /// [`Self::load_preferences`] with the issues in the language the preferences ask for,
    /// `system` standing for the `auto` one.
    pub(crate) fn load_preferences_for(&self, system: Lang) -> (Preferences, Vec<String>) {
        let (prefs, issues) = self.load_preferences_in(Lang::En);
        match prefs.language.resolve(system) {
            Lang::En => (prefs, issues),
            lang => self.load_preferences_in(lang),
        }
    }

    fn load_preferences_in(&self, lang: Lang) -> (Preferences, Vec<String>) {
        let text = match self.read(PREFERENCES) {
            Some(Ok(text)) => text,
            None => return (Preferences::default(), Vec::new()),
            Some(Err(error)) => {
                return (
                    Preferences::default(),
                    vec![preferences_issue(lang, &error.to_string())],
                );
            }
        };
        let (mut prefs, mut issues) = Preferences::from_toml_in(&text, lang);
        if MathFont::by_name(&prefs.math_font).is_none() {
            let font = format!("{:?}", prefs.math_font);
            let unknown = acas_i18n::format_or(
                lang,
                "msg-pref-unknown-font",
                &[("value", &font)],
                &format!("unknown font {font}"),
            );
            issues.push(preferences_issue(lang, &format!("math_font: {unknown}")));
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
        self.load_keymap_in(registry, Lang::En)
    }

    /// [`Self::load_keymap`] with the issues in `lang`.
    pub(crate) fn load_keymap_in(&self, registry: &Registry, lang: Lang) -> (KeyMap, Vec<String>) {
        let Some(Ok(text)) = self.read(KEYMAP) else {
            return (KeyMap::defaults(registry), Vec::new());
        };
        let (keymap, issues) = KeyMap::merge(registry, &text);
        (
            keymap,
            issues
                .iter()
                .map(|issue| keymap_issue(lang, issue))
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

/// `keymap: <issue>` in `lang`.
fn keymap_issue(lang: Lang, issue: &KeymapIssue) -> String {
    let english = issue.to_string();
    let reason = match issue {
        KeymapIssue::NotToml(detail) => {
            acas_i18n::format_or(lang, "msg-keymap-not-toml", &[("detail", detail)], &english)
        }
        KeymapIssue::UnknownCommand(id) => {
            acas_i18n::format_or(lang, "msg-keymap-unknown-command", &[("id", id)], &english)
        }
        KeymapIssue::BadValue(id) => {
            acas_i18n::format_or(lang, "msg-keymap-bad-value", &[("id", id)], &english)
        }
        KeymapIssue::BadChord {
            command,
            keys,
            error,
        } => {
            let error = chord_error(lang, error);
            acas_i18n::format_or(
                lang,
                "msg-keymap-bad-chord",
                &[("command", command), ("keys", keys), ("error", &error)],
                &english,
            )
        }
        KeymapIssue::Conflict {
            mode,
            keys,
            kept,
            dropped,
        } => conflict(
            lang,
            "msg-keymap-conflict",
            *mode,
            keys,
            kept,
            dropped,
            &english,
        ),
        KeymapIssue::PrefixConflict {
            mode,
            keys,
            kept,
            dropped,
        } => conflict(
            lang,
            "msg-keymap-prefix-conflict",
            *mode,
            keys,
            kept,
            dropped,
            &english,
        ),
    };
    acas_i18n::format_or(
        lang,
        "msg-keymap-issue",
        &[("reason", &reason)],
        &format!("keymap: {reason}"),
    )
}

/// The message `id` about two commands that want the keys `keys` in `mode`.
fn conflict(
    lang: Lang,
    id: &str,
    mode: Mode,
    keys: &str,
    kept: &CommandId,
    dropped: &CommandId,
    english: &str,
) -> String {
    let mode = mode.name_in(lang);
    acas_i18n::format_or(
        lang,
        id,
        &[
            ("mode", &mode),
            ("keys", keys),
            ("kept", kept.as_str()),
            ("dropped", dropped.as_str()),
        ],
        english,
    )
}

/// Why a key's text does not parse, in `lang`.
fn chord_error(lang: Lang, error: &ChordError) -> String {
    let english = error.to_string();
    match error {
        ChordError::Empty => acas_i18n::text_or(lang, "msg-chord-empty", &english),
        ChordError::UnknownModifier(name) => {
            acas_i18n::format_or(lang, "msg-chord-modifier", &[("name", name)], &english)
        }
        ChordError::UnknownKey(name) => {
            acas_i18n::format_or(lang, "msg-chord-key", &[("name", name)], &english)
        }
    }
}
