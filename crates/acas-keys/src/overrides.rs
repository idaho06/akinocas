//! Key map overrides from TOML (document-model §6, ADR 0009, ADR 0026 §1): `"command.id" =
//! "keys"`, merged over the built-in defaults, with every problem reported (the app shows them
//! at startup; the file is read with the preferences, P8.2).

use std::collections::BTreeSet;

use acas_commands::{CommandId, Mode, Registry};
use thiserror::Error;

use crate::chord::{ChordError, KeySeq};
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
        let mut map = KeyMap::defaults(registry);
        let table = match toml.parse::<toml::Table>() {
            Ok(table) => table,
            Err(error) => return (map, vec![KeymapIssue::NotToml(error.to_string())]),
        };
        let (overrides, mut issues) = parse_overrides(registry, &table);
        unbind_defaults(&mut map, &overrides);
        resolve_conflicts(&mut map, &overrides, &mut issues);
        (map, issues)
    }
}

/// One entry of the table that parsed: a command and the key sequences it should get.
struct Override {
    /// The command's id.
    id: CommandId,
    /// The modes its keys work in, from the registry.
    modes: Vec<Mode>,
    /// The sequences to bind, in the order given (`""` or `[]` gives none).
    seqs: Vec<KeySeq>,
}

/// The table's entries in id order as overrides, with the parse problems found (also in id
/// order). An unknown id, a wrong-typed value or a bad key sequence is an issue and leaves the
/// command out, so it keeps its defaults.
fn parse_overrides(registry: &Registry, table: &toml::Table) -> (Vec<Override>, Vec<KeymapIssue>) {
    let mut entries: Vec<(&str, &toml::Value)> = table
        .iter()
        .map(|(id, value)| (id.as_str(), value))
        .collect();
    entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
    let mut overrides = Vec::new();
    let mut issues = Vec::new();
    for (id, value) in entries {
        let Some(spec) = registry.get(id) else {
            issues.push(KeymapIssue::UnknownCommand(id.to_string()));
            continue;
        };
        let Some(texts) = sequences(value) else {
            issues.push(KeymapIssue::BadValue(id.to_string()));
            continue;
        };
        // An empty text binds nothing; the first text that does not parse drops the command.
        let seqs = texts
            .iter()
            .filter(|text| !text.is_empty())
            .map(|text| KeySeq::parse(text).map_err(|error| (text.clone(), error)))
            .collect::<Result<Vec<KeySeq>, _>>();
        match seqs {
            Ok(seqs) => overrides.push(Override {
                id: spec.id.clone(),
                modes: spec.modes.clone(),
                seqs,
            }),
            Err((keys, error)) => issues.push(KeymapIssue::BadChord {
                command: id.to_string(),
                keys,
                error,
            }),
        }
    }
    (overrides, issues)
}

/// The key texts a table value gives: a string is one sequence, an array of strings gives
/// several; `None` when the value is neither, or the array holds a non-string.
fn sequences(value: &toml::Value) -> Option<Vec<String>> {
    match value {
        toml::Value::String(text) => Some(vec![text.clone()]),
        toml::Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => None,
    }
}

/// Removes every override's existing bindings in each of its modes, so that an override
/// replaces the defaults (`""` or `[]` leaves the command unbound).
fn unbind_defaults(map: &mut KeyMap, overrides: &[Override]) {
    for o in overrides {
        for &mode in &o.modes {
            map.unbind(mode, &o.id);
        }
    }
}

/// Binds the overrides' sequences mode by mode (modes in order, then overrides in id order,
/// then sequences in the given order), resolving clashes as they come: an override wins over a
/// default, and of two overrides the one whose id sorts first wins. Every clash is an issue.
fn resolve_conflicts(map: &mut KeyMap, overrides: &[Override], issues: &mut Vec<KeymapIssue>) {
    let modes: BTreeSet<Mode> = overrides
        .iter()
        .flat_map(|o| o.modes.iter().copied())
        .collect();
    for mode in modes {
        for o in overrides.iter().filter(|o| o.modes.contains(&mode)) {
            for seq in &o.seqs {
                bind_one(map, mode, o, seq, overrides, issues);
            }
        }
    }
}

/// Binds `seq` of override `o` in `mode`, unless a clash drops it: a clash with another
/// override keeps the other binding, a clash with a default removes the default.
fn bind_one(
    map: &mut KeyMap,
    mode: Mode,
    o: &Override,
    seq: &KeySeq,
    overrides: &[Override],
    issues: &mut Vec<KeymapIssue>,
) {
    let keys = seq.to_string();
    // One pass over the bindings that clash with `seq` (an exact match or a prefix clash), this
    // command's own bindings excluded; the exact clash comes first, then the prefix clashes in
    // binding order.
    let clashes: Vec<(KeySeq, CommandId)> = map
        .of_mode(mode)
        .iter()
        .filter(|(s, id)| id != &o.id && (s == seq || prefix_clash(seq, s)))
        .cloned()
        .collect();
    let (exact, prefixes): (Vec<_>, Vec<_>) = clashes.into_iter().partition(|(s, _)| s == seq);
    let mut dropped = false;
    for (other_seq, other) in exact.into_iter().take(1).chain(prefixes) {
        let other_is_override = is_override(overrides, &other);
        let (kept, lost) = if other_is_override {
            (other.clone(), o.id.clone())
        } else {
            map.remove(mode, &other_seq, &other);
            (o.id.clone(), other.clone())
        };
        let issue = if other_seq == *seq {
            KeymapIssue::Conflict {
                mode,
                keys: keys.clone(),
                kept,
                dropped: lost,
            }
        } else {
            KeymapIssue::PrefixConflict {
                mode,
                keys: keys.clone(),
                kept,
                dropped: lost,
            }
        };
        issues.push(issue);
        if other_is_override {
            // An exact clash with another override drops this sequence, prefix clashes or
            // not; a prefix clash with one only keeps this sequence from being bound.
            if other_seq == *seq {
                return;
            }
            dropped = true;
        }
    }
    if !dropped {
        map.bind(mode, seq.clone(), o.id.clone());
    }
}

/// Whether `a` is a strict prefix of `b`, or `b` is a strict prefix of `a`.
fn prefix_clash(a: &KeySeq, b: &KeySeq) -> bool {
    (a.0.len() < b.0.len() && b.0.starts_with(&a.0))
        || (b.0.len() < a.0.len() && a.0.starts_with(&b.0))
}

/// Whether `id` is one of the overrides.
fn is_override(overrides: &[Override], id: &CommandId) -> bool {
    overrides.iter().any(|o| o.id == *id)
}
