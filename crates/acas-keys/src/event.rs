//! Key events in a small egui-free form (ADR 0017 consequences): a press, a release, or the
//! text a key produced, in the order the windowing system sends them (S5: the text may arrive
//! a frame after its key).

/// A key by its logical meaning. Letters, digits, F-keys and navigation keys are matched by
/// key; punctuation by the text it produces (S5 #3), so it arrives as [`Key::Other`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// A letter, always upper case: `Letter('S')`.
    Letter(char),
    /// A digit `0`–`9`.
    Digit(u8),
    /// A function key `F1`–`F24`.
    F(u8),
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Enter.
    Enter,
    /// Escape.
    Escape,
    /// Tab.
    Tab,
    /// Space.
    Space,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
    /// Insert.
    Insert,
    /// The left Alt key on its own (Alt alone opens the menu bar, S5 #5).
    AltLeft,
    /// Any other modifier key (Shift, Ctrl, the right Alt / AltGr, Super): it never cancels a
    /// text swallow (S5 #2).
    Modifier,
    /// Anything else, punctuation included.
    Other,
}

impl Key {
    /// Whether a press of this key can produce a [`KeyEvent::Text`]: letters, digits, space
    /// and punctuation (arriving as [`Key::Other`]) do; F-keys, the navigation and editing
    /// keys and the modifiers do not (ADR 0017 §5: a key that ran a command swallows only
    /// its own text).
    pub fn produces_text(self) -> bool {
        matches!(
            self,
            Key::Letter(_) | Key::Digit(_) | Key::Space | Key::Other
        )
    }
}

/// The modifiers held with a key. Ctrl includes the platform command key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    /// Shift.
    pub shift: bool,
    /// Ctrl (or Command).
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
}

/// One keyboard event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    /// A key went down, or repeated while held (`repeat`).
    Press {
        /// The key.
        key: Key,
        /// The modifiers held.
        mods: Mods,
        /// Whether this is an auto-repeat of a held key (S5 #9).
        repeat: bool,
    },
    /// A key went up.
    Release {
        /// The key.
        key: Key,
        /// The modifiers held.
        mods: Mods,
    },
    /// Text a key (or the input method) produced.
    Text(String),
}
