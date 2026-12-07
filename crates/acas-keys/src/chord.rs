//! Chords and key sequences, matched exactly (ADR 0017 item 3, S5 #1).

use std::fmt;

use thiserror::Error;

use crate::event::{Key, Mods};

/// The modifier class of a chord. Shift alone is plain; Ctrl+Alt (AltGr on some systems) is
/// never a shortcut (S5 #4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordClass {
    /// No modifier, or Shift only.
    Plain,
    /// Ctrl (or Command), with or without Shift.
    Ctrl,
    /// Alt, with or without Shift.
    Alt,
    /// Ctrl and Alt together.
    CtrlAlt,
    /// Shift alone on a named key or an F-key (`Shift+Tab`, `Shift+F7`; ADR 0027 §11).
    Shift,
}

impl ChordClass {
    /// The class of `mods` pressed with `key`: as [`ChordClass::of`], except that Shift alone on
    /// a named key or an F-key is [`ChordClass::Shift`] (P6.2a).
    pub fn of_key(mods: Mods, key: Key) -> Self {
        let class = ChordClass::of(mods);
        if class == ChordClass::Plain && mods.shift && is_named(key) {
            ChordClass::Shift
        } else {
            class
        }
    }

    /// The class of `mods`.
    pub fn of(mods: Mods) -> Self {
        match (mods.ctrl, mods.alt) {
            (true, true) => ChordClass::CtrlAlt,
            (true, false) => ChordClass::Ctrl,
            (false, true) => ChordClass::Alt,
            (false, false) => ChordClass::Plain,
        }
    }
}

/// What a chord matches: a key (letters, digits, F-keys, navigation) or the text a key
/// produces (punctuation such as `?`, S5 #3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Trigger {
    /// A key, by its logical meaning.
    Key(Key),
    /// The text produced, one character.
    Text(String),
}

/// One chord: a modifier class and a trigger, written `Ctrl+S`, `S`, `F10`, `?`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyChord {
    /// The modifier class.
    pub class: ChordClass,
    /// The key or text.
    pub trigger: Trigger,
}

/// A sequence of chords, written with spaces between them: `C D`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySeq(pub Vec<KeyChord>);

/// Why a chord's text does not parse.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ChordError {
    /// Nothing to parse.
    #[error("empty key")]
    Empty,
    /// An unknown modifier, such as `Hyper+`.
    #[error("unknown modifier `{0}`")]
    UnknownModifier(String),
    /// An unknown key name.
    #[error("unknown key `{0}`")]
    UnknownKey(String),
}

impl KeyChord {
    /// Parses `Ctrl+S`, `Alt+F`, `S` (letters in either case), `7`, `F10`, a key name (`Enter`,
    /// `Esc`, `Tab`, `Space`, `Backspace`, `Delete`, `Insert`, `Up`, `Down`, `Left`, `Right`,
    /// `Home`, `End`, `PageUp`, `PageDown`) or a single punctuation character (`?`, `+`), which is
    /// matched by text. Modifiers are `Ctrl+`, `Alt+` and `Shift+` (Shift is plain, so it is
    /// accepted and dropped).
    pub fn parse(text: &str) -> Result<Self, ChordError> {
        // A trailing `+` is the key itself (`+`, `Shift++`), not a separator.
        let (head, plus) = match text.strip_suffix('+') {
            Some(rest) if rest.is_empty() || rest.ends_with('+') => (rest, true),
            _ => (text, false),
        };
        let mut parts: Vec<&str> = head.split('+').collect();
        if plus {
            parts.pop();
            parts.push("+");
        }
        let last = parts.len() - 1;
        let mut mods = Mods::default();
        for part in &parts[..last] {
            match *part {
                "Ctrl" => mods.ctrl = true,
                "Alt" => mods.alt = true,
                "Shift" => mods.shift = true,
                other => return Err(ChordError::UnknownModifier(other.to_string())),
            }
        }
        let trigger = parse_trigger(parts[last])?;
        // Shift counts only on a named key or an F-key (see `ChordClass::of_key`); a text chord
        // is always plain.
        let class = match &trigger {
            Trigger::Key(key) => ChordClass::of_key(mods, *key),
            Trigger::Text(_) => ChordClass::of(mods),
        };
        Ok(KeyChord { class, trigger })
    }
}

/// The named keys and the text that names them, shared by [`parse_trigger`] and [`write_key`]:
/// `Enter`, `Esc` (which is how [`Key::Escape`] is written), `Tab`, `Space`, `Backspace`,
/// `Delete`, `Insert`, the arrows, `Home`, `End`, `PageUp`, `PageDown`.
const NAMED_KEYS: &[(&str, Key)] = &[
    ("Enter", Key::Enter),
    ("Esc", Key::Escape),
    ("Tab", Key::Tab),
    ("Space", Key::Space),
    ("Backspace", Key::Backspace),
    ("Delete", Key::Delete),
    ("Insert", Key::Insert),
    ("Up", Key::Up),
    ("Down", Key::Down),
    ("Left", Key::Left),
    ("Right", Key::Right),
    ("Home", Key::Home),
    ("End", Key::End),
    ("PageUp", Key::PageUp),
    ("PageDown", Key::PageDown),
];

/// Whether `key` is a named key or an F-key — the keys on which Shift is a chord class of its
/// own (not a letter or a digit, where Shift only changes the character).
fn is_named(key: Key) -> bool {
    matches!(key, Key::F(_)) || NAMED_KEYS.iter().any(|&(_, k)| k == key)
}

/// The number of an `F`-key by its name: `"F1"`..`"F24"` give `Some(1)`..`Some(24)`; anything
/// else (`"F0"`, `"F25"`, `"F"`, `"Enter"`) gives `None`.
pub fn f_key(name: &str) -> Option<u8> {
    let n = name.strip_prefix('F')?.parse::<u8>().ok()?;
    (1..=24).contains(&n).then_some(n)
}

/// Parses the key part of a chord: the text after the last `+`.
fn parse_trigger(text: &str) -> Result<Trigger, ChordError> {
    if text.is_empty() {
        return Err(ChordError::Empty);
    }
    let mut chars = text.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphabetic() {
            return Ok(Trigger::Key(Key::Letter(c.to_ascii_uppercase())));
        }
        if c.is_ascii_digit() {
            return Ok(Trigger::Key(Key::Digit(c as u8 - b'0')));
        }
        if !c.is_alphanumeric() {
            return Ok(Trigger::Text(c.to_string()));
        }
    }
    if let Some(n) = f_key(text) {
        return Ok(Trigger::Key(Key::F(n)));
    }
    if let Some(&(_, key)) = NAMED_KEYS.iter().find(|(name, _)| *name == text) {
        return Ok(Trigger::Key(key));
    }
    Err(ChordError::UnknownKey(text.to_string()))
}

impl KeySeq {
    /// Parses chords separated by single spaces: `C D`, `Ctrl+S`.
    pub fn parse(text: &str) -> Result<Self, ChordError> {
        if text.is_empty() {
            return Err(ChordError::Empty);
        }
        let chords = text
            .split(' ')
            .map(KeyChord::parse)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(KeySeq(chords))
    }
}

/// Writes the key part of a chord: `S`, `7`, `F10`, `Esc`, ….
fn write_key(f: &mut fmt::Formatter<'_>, key: Key) -> fmt::Result {
    match key {
        Key::Letter(c) => write!(f, "{c}"),
        Key::Digit(d) => write!(f, "{d}"),
        Key::F(n) => write!(f, "F{n}"),
        Key::AltLeft => f.write_str("Alt"),
        Key::Modifier => f.write_str("Modifier"),
        Key::Other => f.write_str("Other"),
        // The named keys, by their text in `NAMED_KEYS` (`Esc` for `Key::Escape`).
        _ => f.write_str(
            NAMED_KEYS
                .iter()
                .find(|&&(_, k)| k == key)
                .map_or("Other", |&(name, _)| name),
        ),
    }
}

impl fmt::Display for KeyChord {
    /// The text [`KeyChord::parse`] reads back: `Ctrl+S`, `S`, `F10`, `Esc`, `?`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.class {
            ChordClass::Plain => {}
            ChordClass::Ctrl => f.write_str("Ctrl+")?,
            ChordClass::Alt => f.write_str("Alt+")?,
            ChordClass::CtrlAlt => f.write_str("Ctrl+Alt+")?,
            ChordClass::Shift => f.write_str("Shift+")?,
        }
        match &self.trigger {
            Trigger::Key(key) => write_key(f, *key)?,
            Trigger::Text(text) => f.write_str(text)?,
        }
        Ok(())
    }
}

impl fmt::Display for KeySeq {
    /// The chords separated by spaces.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, chord) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{chord}")?;
        }
        Ok(())
    }
}
