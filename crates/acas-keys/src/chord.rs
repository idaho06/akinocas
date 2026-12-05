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
}

impl ChordClass {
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
    /// `Home`, `End`, `PageUp`, `PageDown`) or a single punctuation character (`?`), which is
    /// matched by text. Modifiers are `Ctrl+`, `Alt+` and `Shift+` (Shift is plain, so it is
    /// accepted and dropped).
    pub fn parse(text: &str) -> Result<Self, ChordError> {
        let parts: Vec<&str> = text.split('+').collect();
        let last = parts.len() - 1;
        let mut ctrl = false;
        let mut alt = false;
        for part in &parts[..last] {
            match *part {
                "Ctrl" => ctrl = true,
                "Alt" => alt = true,
                "Shift" => {}
                other => return Err(ChordError::UnknownModifier(other.to_string())),
            }
        }
        let class = match (ctrl, alt) {
            (true, true) => ChordClass::CtrlAlt,
            (true, false) => ChordClass::Ctrl,
            (false, true) => ChordClass::Alt,
            (false, false) => ChordClass::Plain,
        };
        let trigger = parse_trigger(parts[last])?;
        Ok(KeyChord { class, trigger })
    }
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
    if let Some(rest) = text.strip_prefix('F')
        && let Ok(n) = rest.parse::<u8>()
        && (1..=24).contains(&n)
    {
        return Ok(Trigger::Key(Key::F(n)));
    }
    let key = match text {
        "Enter" => Key::Enter,
        "Esc" => Key::Escape,
        "Tab" => Key::Tab,
        "Space" => Key::Space,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Insert" => Key::Insert,
        "Up" => Key::Up,
        "Down" => Key::Down,
        "Left" => Key::Left,
        "Right" => Key::Right,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        _ => return Err(ChordError::UnknownKey(text.to_string())),
    };
    Ok(Trigger::Key(key))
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
        Key::Up => f.write_str("Up"),
        Key::Down => f.write_str("Down"),
        Key::Left => f.write_str("Left"),
        Key::Right => f.write_str("Right"),
        Key::Home => f.write_str("Home"),
        Key::End => f.write_str("End"),
        Key::PageUp => f.write_str("PageUp"),
        Key::PageDown => f.write_str("PageDown"),
        Key::Enter => f.write_str("Enter"),
        Key::Escape => f.write_str("Esc"),
        Key::Tab => f.write_str("Tab"),
        Key::Space => f.write_str("Space"),
        Key::Backspace => f.write_str("Backspace"),
        Key::Delete => f.write_str("Delete"),
        Key::Insert => f.write_str("Insert"),
        Key::AltLeft => f.write_str("Alt"),
        Key::Modifier => f.write_str("Modifier"),
        Key::Other => f.write_str("Other"),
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
