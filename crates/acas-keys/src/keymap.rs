//! The key map: key sequences per mode, bound to command ids (ADR 0006, ADR 0026 §1: a
//! command's modes come from the registry).

use std::collections::BTreeMap;

use acas_commands::{CommandId, Mode, Registry};

use crate::chord::{KeyChord, KeySeq};

/// What a sequence of chords means in a mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// A complete binding.
    Command(CommandId),
    /// The start of one or more longer bindings (a prefix such as `C`).
    Prefix,
    /// Nothing.
    None,
}

/// Key sequences bound to commands, per mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap {
    bindings: BTreeMap<Mode, Vec<(KeySeq, CommandId)>>,
}

impl KeyMap {
    /// The built-in bindings: every default key sequence of every command, in each of its
    /// modes, in registry order. A default that does not parse is left out (the registry tests
    /// make sure there is none).
    pub fn defaults(registry: &Registry) -> Self {
        let mut map = Self::default();
        for spec in registry.iter() {
            for &mode in &spec.modes {
                for keys in &spec.default_keys {
                    if let Ok(seq) = KeySeq::parse(keys) {
                        map.bind(mode, seq, spec.id.clone());
                    }
                }
            }
        }
        map
    }

    /// Binds `seq` to `id` in `mode`, after any existing bindings.
    pub fn bind(&mut self, mode: Mode, seq: KeySeq, id: CommandId) {
        self.bindings.entry(mode).or_default().push((seq, id));
    }

    /// The bindings of `mode`, empty when the mode has none.
    pub(crate) fn of_mode(&self, mode: Mode) -> &[(KeySeq, CommandId)] {
        self.bindings.get(&mode).map_or(&[], Vec::as_slice)
    }

    /// Removes every binding of `id` in `mode`.
    pub(crate) fn unbind(&mut self, mode: Mode, id: &CommandId) {
        if let Some(bindings) = self.bindings.get_mut(&mode) {
            bindings.retain(|(_, cmd)| cmd != id);
        }
    }

    /// Removes the binding of `seq` to `id` in `mode`, if there is one.
    pub(crate) fn remove(&mut self, mode: Mode, seq: &KeySeq, id: &CommandId) {
        if let Some(bindings) = self.bindings.get_mut(&mode)
            && let Some(pos) = bindings.iter().position(|(s, cmd)| s == seq && cmd == id)
        {
            bindings.remove(pos);
        }
    }

    /// What `chords` mean in `mode`.
    pub fn lookup(&self, mode: Mode, chords: &[KeyChord]) -> Lookup {
        if chords.is_empty() {
            return Lookup::None;
        }
        let mut prefix = false;
        for (seq, id) in self.of_mode(mode) {
            if seq.0.as_slice() == chords {
                return Lookup::Command(id.clone());
            }
            if seq.0.len() > chords.len() && seq.0.starts_with(chords) {
                prefix = true;
            }
        }
        if prefix { Lookup::Prefix } else { Lookup::None }
    }

    /// Whether `id` has a binding in `mode`.
    pub fn binds(&self, mode: Mode, id: &str) -> bool {
        self.of_mode(mode).iter().any(|(_, cmd)| cmd.as_str() == id)
    }

    /// The key sequence of the first binding of `id` in `mode`, `None` when `id` has no
    /// binding in `mode`: the key a menu item shows next to its label (interaction.md §4;
    /// implementation-plan P6.4). It reads the key map, so it follows rebindings (ADR 0006).
    pub fn keys(&self, mode: Mode, id: &str) -> Option<&KeySeq> {
        self.of_mode(mode)
            .iter()
            .find(|(_, cmd)| cmd.as_str() == id)
            .map(|(seq, _)| seq)
    }

    /// The bindings that continue `prefix` in `mode` by one more chord, as (that chord, the
    /// command), in binding order: the which-key popup's rows (P6.6). A longer binding is
    /// listed only through its next chord once.
    pub fn continuations(&self, mode: Mode, prefix: &[KeyChord]) -> Vec<(KeyChord, Lookup)> {
        let mut rows = Vec::new();
        for (seq, id) in self.of_mode(mode) {
            if seq.0.len() <= prefix.len() || !seq.0.starts_with(prefix) {
                continue;
            }
            let chord = seq.0[prefix.len()].clone();
            if rows.iter().any(|(c, _)| *c == chord) {
                continue;
            }
            let lookup = if seq.0.len() == prefix.len() + 1 {
                Lookup::Command(id.clone())
            } else {
                Lookup::Prefix
            };
            rows.push((chord, lookup));
        }
        rows
    }
}

/// Whether a held key repeats `id` (ADR 0017 item 8, S5 #9): navigation and the plot moves do: `nav.*`
/// and the Select-mode moves `select.prev`, `select.next`, `select.parent`, `select.child`,
/// `select.first`, `select.last`, and in Plot mode the cross moves and the zooms
/// (`plot.cross_*`, `plot.zoom_*`; ADR 0028 §10).
pub fn repeats(id: &str) -> bool {
    id.starts_with("nav.")
        || id.starts_with("plot.cross_")
        || id.starts_with("plot.zoom_")
        || matches!(
            id,
            "select.prev"
                | "select.next"
                | "select.parent"
                | "select.child"
                | "select.first"
                | "select.last"
        )
}
