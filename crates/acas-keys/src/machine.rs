//! The key machine (ADR 0017 items 2–8, ADR 0026 §5). It holds only transient key state: the
//! pending prefix, the text swallow and Alt alone. The mode comes from the app state with
//! every event, because a command may change it in the middle of a frame.

use acas_commands::{CommandId, Mode};

use crate::chord::{ChordClass, KeyChord, Trigger};
use crate::event::{Key, KeyEvent, Mods};
use crate::keymap::{KeyMap, Lookup, repeats};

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
    /// 1. **Text swallow (S5 #2):** after a press that can produce text itself (see
    ///    [`crate::Key::produces_text`]) and holds no Ctrl gave [`KeyOutcome::Command`] or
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
    /// 4. **Nothing bound, nothing pending:** in Home, Select, Plot and Help (no text field)
    ///    every plain press, every release of a plain key and every text is `Consumed`, and
    ///    other chords `Pass`. In Author, `Tab` presses and releases are `Consumed` (they never
    ///    reach the author line); everything else `Pass`es. In Form, Menu and Palette (each
    ///    has a text field or a list that takes the keys) everything unbound `Pass`es.
    /// 5. **Alt alone (S5 #5):** a press of `AltLeft` arms it; any other press disarms it; its
    ///    release while armed gives `Command(menu.open)` if `mode` binds `menu.open`, else the
    ///    rules above.
    pub fn feed(&mut self, mode: Mode, map: &KeyMap, event: &KeyEvent) -> KeyOutcome {
        match event {
            KeyEvent::Press { key, mods, repeat } => {
                self.feed_press(mode, map, *key, *mods, *repeat)
            }
            KeyEvent::Release { key, mods } => self.feed_release(mode, map, *key, *mods),
            KeyEvent::Text(text) => self.feed_text(mode, map, text),
        }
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
        self.pending.clear();
        self.swallow_text = false;
        self.alt_alone = false;
    }

    /// A press (rule 2–5): `AltLeft` arms Alt alone, any other press disarms it; a press of a
    /// real key ends the text swallow; then the chord is looked up after the pending prefix,
    /// arming the swallow again only when the press can produce text itself and holds no
    /// Ctrl (rule 1).
    fn feed_press(
        &mut self,
        mode: Mode,
        map: &KeyMap,
        key: Key,
        mods: Mods,
        repeat: bool,
    ) -> KeyOutcome {
        if key == Key::AltLeft {
            // Alt alone: armed, never matched, never ends the swallow; kept from the widgets
            // where there is no text field (rules 1, 4, 5).
            self.alt_alone = true;
            return unbound_outcome(mode, ChordClass::Plain, false);
        }
        self.alt_alone = false;
        if key == Key::Modifier {
            // Never matches and never ends the swallow (rules 1, 2); the mode rule applies
            // with its class.
            return unbound_outcome(mode, ChordClass::of(mods), false);
        }
        self.swallow_text = false;
        let class = ChordClass::of_key(mods, key);
        let chord = KeyChord {
            class,
            trigger: Trigger::Key(key),
        };
        let lookup = if class == ChordClass::CtrlAlt {
            // AltGr is never a shortcut (rule 2, S5 #4).
            Lookup::None
        } else {
            self.lookup_with(map, mode, &chord)
        };
        // Rule 1: only a press that can produce a text event of its own arms the swallow — a
        // key that cannot produce text (an F-key, Enter, Tab, an arrow, …) never gets one, and
        // neither does a Ctrl chord (ADR 0017 §5).
        let arm_swallow = key.produces_text() && !mods.ctrl;
        self.apply_lookup(
            lookup,
            repeat,
            arm_swallow,
            unbound_outcome(mode, class, key == Key::Tab),
        )
    }

    /// A release: never looked up and never changes the pending prefix; the release of an
    /// armed `AltLeft` opens the menu where `mode` binds it (rule 5), else rule 4.
    fn feed_release(&mut self, mode: Mode, map: &KeyMap, key: Key, mods: Mods) -> KeyOutcome {
        if key == Key::AltLeft && self.alt_alone {
            self.alt_alone = false;
            if map.binds(mode, "menu.open") {
                self.swallow_text = true;
                return KeyOutcome::Command(CommandId::new("menu.open"));
            }
        }
        unbound_outcome(mode, ChordClass::of(mods), key == Key::Tab)
    }

    /// A text: swallowed whole after a command or a pending prefix (rule 1), else looked up as
    /// a plain text chord after the pending prefix (rules 2–4).
    fn feed_text(&mut self, mode: Mode, map: &KeyMap, text: &str) -> KeyOutcome {
        if self.swallow_text {
            self.swallow_text = false;
            return KeyOutcome::Consumed;
        }
        let chord = KeyChord {
            class: ChordClass::Plain,
            trigger: Trigger::Text(text.to_string()),
        };
        let lookup = self.lookup_with(map, mode, &chord);
        // A text trigger arms the swallow as before: its own text is the event itself, so a
        // following text is the next one to swallow (rule 1).
        self.apply_lookup(
            lookup,
            false,
            true,
            unbound_outcome(mode, ChordClass::Plain, false),
        )
    }

    /// Applies the lookup of the pending prefix plus one more chord (rules 3–4): a command
    /// clears the pending prefix and, unless `repeat` holds a key whose command does not
    /// [`repeats`] (a held key runs a non-navigation command only once, rule 3, S5 #9),
    /// arms the text swallow when `arm` is set; a prefix keeps the chord on the pending prefix
    /// and arms the swallow the same way; nothing with a prefix pending cancels the prefix.
    /// `unbound` is the rule 4 outcome when the lookup found nothing and nothing is pending.
    fn apply_lookup(
        &mut self,
        lookup: Lookup,
        repeat: bool,
        arm: bool,
        unbound: KeyOutcome,
    ) -> KeyOutcome {
        match lookup {
            Lookup::Command(id) => {
                self.pending.clear();
                if repeat && !repeats(id.as_str()) {
                    KeyOutcome::Consumed
                } else {
                    self.swallow_text = arm;
                    KeyOutcome::Command(id)
                }
            }
            Lookup::Prefix => {
                self.swallow_text = arm;
                KeyOutcome::Pending
            }
            Lookup::None => {
                if self.has_pending() {
                    self.pending.clear();
                    KeyOutcome::Consumed
                } else {
                    unbound
                }
            }
        }
    }

    /// Looks up the pending prefix plus `chord` in `mode`: the chord is pushed onto the pending
    /// prefix for the lookup and popped again unless the lookup is [`Lookup::Prefix`], in which
    /// case it stays as the new pending prefix.
    fn lookup_with(&mut self, map: &KeyMap, mode: Mode, chord: &KeyChord) -> Lookup {
        self.pending.push(chord.clone());
        let lookup = map.lookup(mode, &self.pending);
        if lookup != Lookup::Prefix {
            self.pending.pop();
        }
        lookup
    }
}

/// Rule 4: the outcome of an event that is not looked up (a release, a modifier press) or that
/// matched nothing with nothing pending. Home, Select, Plot and Help (no text field — the help
/// pane keeps every plain key from the widgets, like Home) keep every plain key and text from
/// the widgets, Author keeps `Tab` from the author line, Form, Menu and Palette (each has a
/// text field or a list that takes the keys) pass everything on — in the palette the query
/// field takes every unbound key and text. `tab` tells whether the event is a `Tab`.
fn unbound_outcome(mode: Mode, class: ChordClass, tab: bool) -> KeyOutcome {
    match mode {
        Mode::Home | Mode::Select | Mode::Plot | Mode::Help => {
            if matches!(class, ChordClass::Plain | ChordClass::Shift) {
                KeyOutcome::Consumed
            } else {
                KeyOutcome::Pass
            }
        }
        Mode::Author => {
            if tab {
                KeyOutcome::Consumed
            } else {
                KeyOutcome::Pass
            }
        }
        Mode::Form | Mode::Menu | Mode::Palette => KeyOutcome::Pass,
    }
}
