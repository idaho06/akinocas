//! Key map overrides from TOML (document-model §6, ADR 0009, ADR 0026 §1): `"command.id" =
//! "keys"`, merged over the built-in defaults, with every problem reported (the app shows them
//! at startup; the file is read with the preferences, P8.2).

use acas_commands::{CommandId, Mode, Registry};
use thiserror::Error;

use crate::chord::ChordError;
use crate::keymap::KeyMap;

/// A problem found while merging overrides. Nothing is fatal: the rest is still merged.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum KeymapIssue {
    /// The text is not TOML; the defaults are used.
    #[error("key map is not valid TOML: {0}")]
    NotToml(String),
    /// A key names no command; it is ignored.
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
    /// A value is neither a string nor an array of strings; the command keeps its defaults.
    #[error("`{0}`: expected a key sequence or a list of them")]
    BadValue(String),
    /// A key sequence does not parse; the command keeps its defaults.
    #[error("`{command}`: bad key `{keys}`: {error}")]
    BadChord {
        /// The command.
        command: String,
        /// The text that does not parse.
        keys: String,
        /// Why.
        error: ChordError,
    },
    /// Two commands want the same sequence in a mode: an override wins over a default, and of
    /// two overrides the one whose id sorts first wins; the other loses that binding.
    #[error("{mode:?}: `{keys}` is `{kept}`, no longer `{dropped}`")]
    Conflict {
        /// The mode.
        mode: Mode,
        /// The sequence, as written by [`crate::KeySeq`]'s `Display`.
        keys: String,
        /// The command that keeps it.
        kept: CommandId,
        /// The command that loses it.
        dropped: CommandId,
    },
    /// An override is a prefix of another command's binding in a mode, or the other way round:
    /// the override wins and the other binding is dropped.
    #[error("{mode:?}: `{keys}` of `{kept}` clashes with a binding of `{dropped}`")]
    PrefixConflict {
        /// The mode.
        mode: Mode,
        /// The overriding sequence.
        keys: String,
        /// The overriding command.
        kept: CommandId,
        /// The command whose binding is dropped.
        dropped: CommandId,
    },
}

impl KeyMap {
    /// The registry's default bindings with the overrides in `toml` merged over them.
    ///
    /// Each entry `"id" = "keys"` (or `"id" = ["keys", …]`) replaces every default key
    /// sequence of that command, in each of its modes (the registry gives the modes); `""` or
    /// `[]` unbinds it. Then conflicts are resolved and reported per mode, overrides winning
    /// (see [`KeymapIssue`]). Issues come in this order: parse problems first (file order of
    /// the ids, sorted), then conflicts by mode, then by sequence.
    pub fn merge(registry: &Registry, toml: &str) -> (KeyMap, Vec<KeymapIssue>) {
        let _ = (registry, toml);
        todo!("P5.5")
    }
}
