//! The key machine (ADR 0017 items 2–8, ADR 0026 §5). It holds only transient key state: the
//! pending prefix, the text swallow and Alt alone. The mode comes from the app state with
//! every event, because a command may change it in the middle of a frame.

use acas_commands::{CommandId, Mode};

use crate::chord::KeyChord;
use crate::event::KeyEvent;
use crate::keymap::{KeyMap, Lookup};

/// What the adapter does with one event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOutcome {
    /// Run this command; the event is dropped.
    Command(CommandId),
    /// A prefix is pending; the event is dropped.
    Pending,
    /// Handled without a command (a swallowed text, a cancelled prefix, a key Home mode keeps
    /// from the widgets, a repeat that does not repeat); the event is dropped.
    Consumed,
    /// Not ours: the event goes on to the widgets.
    Pass,
}

/// The transient key state.
#[derive(Clone, Debug, Default)]
pub struct KeyMachine {
    pending: Vec<KeyChord>,
    swallow_text: bool,
    alt_alone: bool,
}

impl KeyMachine {
    /// A machine with nothing pending.
    pub fn new() -> Self {
        Self::default()
    }

    /// Handles one event in `mode` with the bindings of `map`. The rules:
    ///
    /// 1. **Text swallow (S5 #2):** after an event gave [`KeyOutcome::Command`] or
    ///    [`KeyOutcome::Pending`], the next [`KeyEvent::Text`] is [`KeyOutcome::Consumed`],
    ///    even a frame later. Any press of a key other than [`crate::Key::Modifier`] and
    ///    [`crate::Key::AltLeft`] ends the swallow first.
    /// 2. **Chords (S5 #1, #3, #4):** a press is matched as a [`crate::Trigger::Key`] chord with
    ///    [`crate::ChordClass::of`] its mods; a text as a plain [`crate::Trigger::Text`] chord.
    ///    A `CtrlAlt` press never matches. Modifier keys never match.
    /// 3. **Lookup:** the pending chords plus this one are looked up in `mode`:
    ///    - a command: the pending prefix is cleared and the outcome is `Command`, unless the
    ///      press is a repeat and the command does not [`crate::repeats`] (then `Consumed`);
    ///    - a prefix: the chord is added to the pending prefix, `Pending`;
    ///    - nothing, with a prefix pending: the prefix is cleared, `Consumed` (also for `Esc`).
    /// 4. **Nothing bound, nothing pending:** in Home, Select and Plot (no text field) every
    ///    plain press, every release of a plain key and every text is `Consumed`, and other
    ///    chords `Pass`. In Author, `Tab` presses and releases are `Consumed` (they never
    ///    reach the author line); everything else `Pass`es. In Form and Menu everything
    ///    unbound `Pass`es.
    /// 5. **Alt alone (S5 #5):** a press of `AltLeft` arms it; any other press disarms it; its
    ///    release while armed gives `Command(menu.open)` if `mode` binds `menu.open`, else the
    ///    rules above.
    pub fn feed(&mut self, mode: Mode, map: &KeyMap, event: &KeyEvent) -> KeyOutcome {
        let _ = (mode, map, event);
        todo!("P5.4")
    }

    /// The pending prefix, empty when none (for the which-key popup, P6.6).
    pub fn pending(&self) -> &[KeyChord] {
        &self.pending
    }

    /// Whether a prefix is pending.
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Clears the pending prefix and the text swallow (when the mode changes from outside,
    /// such as a click).
    pub fn reset(&mut self) {
        let _ = (Lookup::None, &self.swallow_text, &self.alt_alone);
        todo!("P5.4")
    }
}
