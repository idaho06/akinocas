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
        let _ = registry;
        todo!("P5.4")
    }

    /// Binds `seq` to `id` in `mode`, after any existing bindings.
    pub fn bind(&mut self, mode: Mode, seq: KeySeq, id: CommandId) {
        let _ = (mode, seq, id);
        todo!("P5.4")
    }

    /// What `chords` mean in `mode`.
    pub fn lookup(&self, mode: Mode, chords: &[KeyChord]) -> Lookup {
        let _ = (mode, chords);
        todo!("P5.4")
    }

    /// Whether `id` has a binding in `mode`.
    pub fn binds(&self, mode: Mode, id: &str) -> bool {
        let _ = (mode, id);
        todo!("P5.4")
    }

    /// The bindings that continue `prefix` in `mode` by one more chord, as (that chord, the
    /// command), in binding order: the which-key popup's rows (P6.6). A longer binding is
    /// listed only through its next chord once.
    pub fn continuations(&self, mode: Mode, prefix: &[KeyChord]) -> Vec<(KeyChord, Lookup)> {
        let _ = (mode, prefix);
        todo!("P5.4")
    }
}

/// Whether a held key repeats `id` (ADR 0017 item 8, S5 #9): only navigation does: `nav.*`
/// and the Select-mode moves `select.prev`, `select.next`, `select.parent`, `select.child`,
/// `select.first`, `select.last`.
pub fn repeats(id: &str) -> bool {
    let _ = id;
    todo!("P5.4")
}
