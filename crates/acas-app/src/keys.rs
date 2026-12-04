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
    let ctrl = modifiers.ctrl || modifiers.command || modifiers.mac_cmd;
    match (ctrl, modifiers.alt) {
        (false, false) => Chord::Plain,
        (true, false) => Chord::Ctrl,
        (false, true) => Chord::Alt,
        (true, true) => Chord::CtrlAlt,
    }
}

/// Whether `key` is a modifier key (Shift, Ctrl, Alt, Super; left or right).
pub fn is_modifier_key(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
    )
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

    /// Switches to `mode`, for the app to overrule the layer (an input that does not parse keeps
    /// the author line open after Enter).
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Feeds one frame's events, in order: each event goes to the handler of the mode current at
    /// that point, because a key may change the mode for the events after it.
    pub fn process(&mut self, events: Vec<Event>) -> KeyOutput {
        let mut out = KeyOutput::default();
        for event in events {
            if self.swallow(&event) {
                continue;
            }
            let handled = match self.mode {
                Mode::Home => self.home(&event, &mut out),
                Mode::Author => self.author(&event, &mut out),
            };
            if !handled {
                out.kept.push(event);
            }
        }
        out
    }

    /// The `Text` of a handled key may arrive in a later frame: drop the first `Text` while
    /// `swallow_text` is set. Any non-modifier key press cancels the swallow and is not dropped.
    fn swallow(&mut self, event: &Event) -> bool {
        match event {
            Event::Text(_) if self.swallow_text => {
                self.swallow_text = false;
                true
            }
            Event::Key {
                key, pressed: true, ..
            } if !is_modifier_key(*key) => {
                self.swallow_text = false;
                false
            }
            _ => false,
        }
    }

    /// Home: every plain-chord key and all text are handled; other chords pass through.
    fn home(&mut self, event: &Event, out: &mut KeyOutput) -> bool {
        match event {
            Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } => {
                if chord(*modifiers) != Chord::Plain {
                    return false;
                }
                if *pressed
                    && !is_modifier_key(*key)
                    && let Some(command) = Self::home_command(*key, *repeat)
                {
                    self.apply(command, out);
                }
                true
            }
            Event::Text(_) => true,
            _ => false,
        }
    }

    /// The command of a plain-chord Home key press, if bound; repeats only reach navigation.
    fn home_command(key: Key, repeat: bool) -> Option<KeyCommand> {
        let command = match key {
            Key::A if !repeat => KeyCommand::AuthorStart,
            Key::S if !repeat => KeyCommand::Simplify,
            Key::ArrowUp => KeyCommand::NavPrev,
            Key::ArrowDown => KeyCommand::NavNext,
            Key::Home => KeyCommand::NavFirst,
            Key::End => KeyCommand::NavLast,
            _ => return None,
        };
        Some(command)
    }

    /// Author: only Enter, Escape and Tab are handled; everything else reaches the text field.
    fn author(&mut self, event: &Event, out: &mut KeyOutput) -> bool {
        let Event::Key {
            key,
            pressed,
            modifiers,
            ..
        } = event
        else {
            return false;
        };
        if *key == Key::Tab {
            return true;
        }
        if !*pressed {
            return false;
        }
        let command = match (*key, chord(*modifiers)) {
            (Key::Enter, Chord::Plain) => KeyCommand::AuthorAccept,
            (Key::Escape, _) => KeyCommand::AuthorCancel,
            _ => return false,
        };
        self.apply(command, out);
        true
    }

    /// Records a recognised command: pushes it to `out`, swallows its `Text`, and moves to the
    /// command's mode (AuthorStart enters Author, accepting or cancelling returns Home).
    fn apply(&mut self, command: KeyCommand, out: &mut KeyOutput) {
        out.commands.push(command);
        self.swallow_text = true;
        self.mode = match command {
            KeyCommand::AuthorStart => Mode::Author,
            KeyCommand::AuthorAccept | KeyCommand::AuthorCancel => Mode::Home,
            _ => self.mode,
        };
    }
}
