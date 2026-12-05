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
        let _ = mods;
        todo!("P5.4")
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
        let _ = text;
        todo!("P5.4")
    }
}

impl KeySeq {
    /// Parses chords separated by single spaces: `C D`, `Ctrl+S`.
    pub fn parse(text: &str) -> Result<Self, ChordError> {
        let _ = text;
        todo!("P5.4")
    }
}

impl fmt::Display for KeyChord {
    /// The text [`KeyChord::parse`] reads back: `Ctrl+S`, `S`, `F10`, `Esc`, `?`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("P5.4")
    }
}

impl fmt::Display for KeySeq {
    /// The chords separated by spaces.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("P5.4")
    }
}
