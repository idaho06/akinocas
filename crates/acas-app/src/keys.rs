//! The keyboard layer (ADR 0017 §2–§8; spike S5 #1–#4, #9), Phase 2 version: two modes (Home,
//! Author) and a few hard-wired keys. It runs at the start of every frame on egui's events, before
//! any widget. Temporary: Phase 5 replaces the modes and the key map with `acas-keys`; the
//! chord and text-swallowing rules stay.

use eframe::egui::{Event, Key, Modifiers};

/// The modifier class of a chord, matched exactly (S5 #1): Alt+S is not S.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chord {
    /// No modifier, or Shift only (letter commands are case-insensitive, as in Derive).
    Plain,
    /// Ctrl (or Cmd).
    Ctrl,
    /// Alt.
    Alt,
    /// Ctrl+Alt, which may be AltGr on Windows: never a shortcut (S5 #4).
    CtrlAlt,
}

/// The chord class of `modifiers`.
pub fn chord(modifiers: Modifiers) -> Chord {
    let _ = modifiers;
    todo!("P2.8a")
}

/// Whether `key` is a modifier key (Shift, Ctrl, Alt, Super; left or right).
pub fn is_modifier_key(key: Key) -> bool {
    let _ = key;
    todo!("P2.8a")
}

/// Which part of the window owns the keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The entry list: letters are commands.
    #[default]
    Home,
    /// The author line: keys type text, except the few the layer handles.
    Author,
}

/// A command the layer recognised (Phase 2 only; Phase 5 uses the command registry's ids).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCommand {
    /// `A` in Home: focus the author line.
    AuthorStart,
    /// `Enter` in Author: append the typed entry.
    AuthorAccept,
    /// `Esc` in Author: leave the author line.
    AuthorCancel,
    /// `S` in Home: simplify the highlighted entry.
    Simplify,
    /// `↑` in Home.
    NavPrev,
    /// `↓` in Home.
    NavNext,
    /// `Home` in Home.
    NavFirst,
    /// `End` in Home.
    NavLast,
}

/// What one frame's events produced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyOutput {
    /// The commands, in event order.
    pub commands: Vec<KeyCommand>,
    /// The events the layer did not handle, in order, to give back to egui.
    pub kept: Vec<Event>,
}

/// The mode machine plus the text-swallowing state, which lasts across frames.
#[derive(Clone, Debug, Default)]
pub struct KeyLayer {
    mode: Mode,
    swallow_text: bool,
}

impl KeyLayer {
    /// A layer in Home mode.
    pub fn new() -> Self {
        Self::default()
    }

    /// The current mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Feeds one frame's events, in order: each event goes to the handler of the mode current at
    /// that point, because a key may change the mode for the events after it.
    pub fn process(&mut self, events: Vec<Event>) -> KeyOutput {
        let _ = (events, self.swallow_text);
        todo!("P2.8a")
    }
}
